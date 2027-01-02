#[cfg(unix)]
static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(unix)]
extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, std::sync::atomic::Ordering::SeqCst);
}
// Optional locked-at-start Unix service. The browser bridge supplies an explicit
// unlock once per service session. The passphrase is never written by this service.
#[cfg(unix)]
fn main() -> std::io::Result<()> {
    use mnemos_native_messaging::{Session, service};
    use std::{
        io,
        os::unix::{
            fs::{FileTypeExt, PermissionsExt},
            net::UnixListener,
        },
        path::PathBuf,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
            mpsc,
        },
        time::{Duration, Instant},
    };
    let mut idle = 900u64;
    let mut backup: Option<PathBuf> = None;
    let mut every = 3600u64;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--idle-seconds" => {
                idle = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|n| (30..=86400).contains(n))
                    .ok_or(io::ErrorKind::InvalidInput)?
            }
            "--backup-dir" => {
                backup = Some(
                    args.next()
                        .map(PathBuf::from)
                        .ok_or(io::ErrorKind::InvalidInput)?,
                )
            }
            "--backup-every" => {
                every = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|n| (60..=86400).contains(n))
                    .ok_or(io::ErrorKind::InvalidInput)?
            }
            "--help" => {
                println!(
                    "mnemos-service [--idle-seconds 900] [--backup-dir PRIVATE_DIRECTORY --backup-every 3600]\nUnix runtime socket. Starts locked. Ctrl+C or systemd stop terminates the service."
                );
                return Ok(());
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
    }
    if let Some(path) = &backup {
        service::check_directory(path)?;
    }
    // SAFETY: the handler only stores to a lock-free atomic and returns.
    unsafe {
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t);
    }
    let directory = service::runtime_directory()?;
    let socket = directory.join("service.sock");
    // A lock held by the running process permits safe stale-socket recovery.
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join("service.lock"))?;
    use std::os::fd::AsRawFd;
    // SAFETY: a live owned descriptor and constant flock flags are passed.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::ErrorKind::AddrInUse.into());
    }
    if let Ok(meta) = socket.symlink_metadata() {
        if !meta.file_type().is_socket() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        std::fs::remove_file(&socket)?;
    }
    let listener = UnixListener::bind(&socket)?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
    let (sender, requests) = mpsc::sync_channel::<(
        mnemos_native_messaging::Frame,
        mpsc::SyncSender<mnemos_native_messaging::Frame>,
    )>(8);
    let connections = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            if connections.fetch_add(1, Ordering::SeqCst) >= 16 {
                connections.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let count = connections.clone();
            let queue = sender.clone();
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
                // One request at a time per stream. Secret buffers are zeroized.
                while let Ok(frame) = service::read(&mut stream) {
                    let (reply, response) = mpsc::sync_channel(1);
                    if queue.try_send((frame, reply)).is_err() {
                        break;
                    }
                    let Ok(bytes) = response.recv_timeout(Duration::from_secs(30)) else {
                        break;
                    };
                    if service::write(&mut stream, &bytes).is_err() {
                        break;
                    }
                }
                count.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    let mut session = Session::default();
    let mut activity = Instant::now();
    let mut last_backup = Instant::now();
    let started = Instant::now();
    let mut successful_backups = 0u64;
    let mut failed_backups = 0u64;
    while !STOP.load(Ordering::SeqCst) {
        if let Ok((frame, reply)) = requests.recv_timeout(Duration::from_secs(1)) {
            // Unauthenticated status/hello traffic never keeps an unlocked vault alive.
            if activity.elapsed() >= Duration::from_secs(idle) {
                session = Session::default();
            }
            let mut response = session.reply(&frame);
            #[derive(serde::Deserialize)]
            struct Operation<'a> {
                op: &'a str,
            }
            #[derive(serde::Deserialize)]
            struct Control<'a> {
                #[serde(borrow)]
                op: &'a str,
                #[serde(borrow)]
                request: Option<Operation<'a>>,
            }
            let request = serde_json::from_slice::<Control<'_>>(&frame).ok();
            if request.as_ref().is_some_and(|r| r.op == "hello") {
                response=mnemos_native_messaging::Frame::new(serde_json::to_vec(&serde_json::json!({"ok":true,"data":{"protocol":2,"service":true,"locked":!session.is_unlocked(),"vault":session.vault_label(),"capabilities":["vault_selection"],"uptime_seconds":started.elapsed().as_secs(),"successful_backups":successful_backups,"failed_backups":failed_backups}})).expect("JSON value"));
            }
            let result: serde_json::Value = serde_json::from_slice(&response).unwrap_or_default();
            if result["ok"] == true
                && !matches!(request.as_ref().map(|r| r.op), Some("hello" | "automation"))
            {
                activity = Instant::now();
            }
            // Capture is useful activity. Background retrieval/status cannot extend unlock.
            if result["ok"] == true
                && request.as_ref().is_some_and(|r| r.op == "automation")
                && request
                    .as_ref()
                    .and_then(|r| r.request.as_ref())
                    .is_some_and(|r| r.op == "capture")
            {
                activity = Instant::now();
            }
            drop(frame);
            let _ = reply.send(response);
        }
        if activity.elapsed() >= Duration::from_secs(idle) {
            session = Session::default();
        }
        if last_backup.elapsed() >= Duration::from_secs(every) {
            if let Some(dir) = &backup {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                // A new file for every snapshot. Never overwrite a recovery copy.
                if session.is_unlocked() {
                    if session.backup(&dir.join(format!("mnemos-{stamp}.snapshot"))) {
                        successful_backups += 1;
                    } else {
                        failed_backups += 1;
                    }
                }
            }
            last_backup = Instant::now();
        }
    }
    drop(session);
    std::fs::remove_file(socket)?;
    Ok(())
}
#[cfg(not(unix))]
fn main() {
    eprintln!("The background service transport currently supports Unix only.");
    std::process::exit(1);
}
