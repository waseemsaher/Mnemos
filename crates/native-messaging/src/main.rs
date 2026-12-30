//! A single stdio port owns a single vault session. No socket or persistent service.
mod protocol;

use protocol::Session;
use serde::Deserialize;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;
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

fn run(input: mpsc::Receiver<Frame>, output: &mut impl Write, idle: Duration) {
    let mut session = Session::default();
    while let Ok(frame) = input.recv_timeout(idle) {
        let response = session.reply(&frame);
        if write_frame(output, &response).is_err() {
            break;
        }
    }
}

fn main() {
    if !allowed(&std::env::args_os().skip(1).collect::<Vec<_>>()) {
        return;
    }
    // Reading on a separate thread keeps the idle deadline active even if the
    // caller stops halfway through a frame. A zero-size channel bounds queuing.
    let (sender, receiver) = mpsc::sync_channel(0);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        while let Ok(frame) = read_frame(&mut input) {
            if sender.send(frame).is_err() {
                break;
            }
        }
    });
    run(receiver, &mut io::stdout().lock(), IDLE);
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
        let mut output = Vec::new();
        run(receiver, &mut output, Duration::from_millis(10));
        assert!(sender.send(Zeroizing::new(vec![1])).is_err());
        assert!(!output.is_empty());
    }
}
