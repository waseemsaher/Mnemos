//! A single stdio port owns a single vault session. No socket or persistent service.
mod protocol;

use protocol::Session;
use serde::Deserialize;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const MAX_FRAME: usize = 900 * 1024; // Chrome caps native responses at 1 MiB.
const IDLE: Duration = Duration::from_secs(120);
type Frame = Zeroizing<Vec<u8>>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ids {
    host: String,
    chromium_id: String,
    firefox_id: String,
}

// The browser also checks its manifest. Arguments alone do not authenticate
// local processes. The vault still requires a fresh passphrase for each port.
fn allowed(args: &[OsString]) -> bool {
    let ids: Ids = serde_json::from_str(include_str!("../../../apps/extension/identifiers.json"))
        .expect("embedded browser identifiers");
    let origin = format!("chrome-extension://{}/", ids.chromium_id);
    match args {
        [arg] => arg == origin.as_str(),
        [arg, handle] if arg == origin.as_str() => handle
            .to_str()
            .and_then(|s| s.strip_prefix("--parent-window="))
            .is_some_and(|h| h.parse::<u64>().is_ok()),
        [manifest, id] => {
            id == ids.firefox_id.as_str()
                && Path::new(manifest).is_absolute()
                && Path::new(manifest)
                    .file_name()
                    .is_some_and(|name| name == format!("{}.json", ids.host).as_str())
        }
        _ => false,
    }
}

// Reject large messages before allocating and truncated messages before parsing.
fn read_frame(input: &mut impl Read) -> io::Result<Frame> {
    let mut len = [0_u8; 4];
    input.read_exact(&mut len)?;
    let size = u32::from_ne_bytes(len) as usize;
    if !(1..=MAX_FRAME).contains(&size) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut frame = Zeroizing::new(vec![0; size]);
    input.read_exact(&mut frame)?;
    Ok(frame)
}

fn write_frame(output: &mut impl Write, frame: &[u8]) -> io::Result<()> {
    let size = frame.len();
    if !(1..=MAX_FRAME).contains(&size) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    output.write_all(&(size as u32).to_ne_bytes())?;
    output.write_all(frame)?;
    output.flush()
}

// Only the I/O thread touches the streams. It cannot read a new request until
// the previous reply is completely written. There is no queue of plaintext.
fn pump(
    mut reader: impl Read,
    mut writer: impl Write,
    requests: mpsc::SyncSender<Frame>,
    replies: mpsc::Receiver<Frame>,
) {
    while let Ok(frame) = read_frame(&mut reader) {
        if requests.send(frame).is_err() {
            break;
        }
        let Ok(reply) = replies.recv() else { break };
        if write_frame(&mut writer, &reply).is_err() {
            break;
        }
    }
}

fn run(input: mpsc::Receiver<Frame>, output: mpsc::SyncSender<Frame>, idle: Duration) {
    let mut session = Session::default();
    loop {
        let start = Instant::now();
        let Ok(frame) = input.recv_timeout(idle) else {
            break;
        };
        if start.elapsed() >= idle {
            break;
        }
        // The pump is waiting for exactly this reply. A blocked stdout write
        // never holds the vault thread, even if the browser stops reading.
        let response = session.reply(&frame);
        drop(frame);
        if output.send(response).is_err() {
            break;
        }
    }
}

fn main() {
    if !allowed(&std::env::args_os().skip(1).collect::<Vec<_>>()) {
        return;
    }
    let (requests, input) = mpsc::sync_channel(0);
    let (output, replies) = mpsc::sync_channel(0);
    std::thread::spawn(move || pump(io::stdin().lock(), io::stdout().lock(), requests, replies));
    run(input, output, IDLE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn strict_browser_origins() {
        let origin = OsString::from("chrome-extension://domodghcdamfepclcnnnhfomlndmpibp/");
        assert!(allowed(std::slice::from_ref(&origin)));
        assert!(allowed(&[origin.clone(), "--parent-window=0".into()]));
        assert!(!allowed(&[origin, "--vault=foo".into()]));
        assert!(!allowed(&[]));
        assert!(!allowed(&["chrome-extension://another/".into()]));
        let path = std::env::temp_dir().join("io.github.waseemsaher.mnemos.json");
        assert!(allowed(&[
            path.clone().into(),
            "{46c37ba8-f641-401c-beb3-aaf4299536fd}".into()
        ]));
        assert!(!allowed(&[path.into(), "different".into()]));
    }

    #[test]
    fn byte_length_round_trip_and_malformed_frames() {
        let mut data = Vec::new();
        let frame = json!({"query":"مدار"}).to_string();
        write_frame(&mut data, frame.as_bytes()).unwrap();
        assert_eq!(data.len(), frame.len() + 4);
        assert_eq!(*read_frame(&mut data.as_slice()).unwrap(), frame.as_bytes());
        data.pop();
        assert!(read_frame(&mut data.as_slice()).is_err());
        for size in [0_u32, (MAX_FRAME + 1) as u32, u32::MAX] {
            assert_eq!(
                read_frame(&mut size.to_ne_bytes().as_slice())
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::InvalidData
            );
        }
        let mut output = Vec::new();
        assert!(write_frame(&mut output, &vec![0; MAX_FRAME + 1]).is_err());
        assert!(output.is_empty());
    }

    #[test]
    fn session_stops_while_stream_is_still_open() {
        let (sender, receiver) = mpsc::sync_channel(1);
        sender
            .send(Zeroizing::new(br#"{"op":"hello"}"#.to_vec()))
            .unwrap();
        let (output, replies) = mpsc::sync_channel(1);
        run(receiver, output, Duration::from_millis(50));
        assert!(sender.send(Zeroizing::new(vec![1])).is_err());
        assert!(!replies.recv().unwrap().is_empty());
    }

    #[test]
    fn stalled_output_cannot_extend_the_session_or_accept_a_second_request() {
        struct Stalled(mpsc::Sender<()>, mpsc::Receiver<()>);
        impl Write for Stalled {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                Ok(data.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                self.0.send(()).unwrap();
                self.1.recv().unwrap();
                Ok(())
            }
        }
        let mut data = Vec::new();
        for _ in 0..2 {
            write_frame(&mut data, br#"{"op":"hello"}"#).unwrap();
        }
        let (requests, input) = mpsc::sync_channel(0);
        let (output, replies) = mpsc::sync_channel(0);
        let (entered, blocked) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let (done, stopped) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            pump(data.as_slice(), Stalled(entered, wait), requests, replies);
        });
        let session = std::thread::spawn(move || {
            run(input, output, Duration::from_millis(250));
            done.send(()).unwrap();
        });
        blocked.recv_timeout(Duration::from_secs(5)).unwrap();
        // Verify that the vault thread exits *before* allowing the write.
        let result = stopped.recv_timeout(Duration::from_secs(5));
        release.send(()).unwrap();
        result.unwrap();
        worker.join().unwrap();
        session.join().unwrap();
        assert!(blocked.try_recv().is_err());
    }
}
