//! Native Messaging bridge to an explicitly installed service. No unlock secret
//! on disk or command line. Each browser request uses a short-lived Unix stream.
#[cfg(unix)]
fn main() -> std::io::Result<()> {
    use mnemos_native_messaging::service;
    if !mnemos_native_messaging::allowed(&std::env::args_os().skip(1).collect::<Vec<_>>()) {
        return Ok(());
    }
    // Browser manifests restrict the caller. As with the original host, a same-
    // login local process is trusted and can attempt to unlock with a passphrase.
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    while let Ok(frame) = service::read(&mut input) {
        let reply = match service::connect().and_then(|mut s| {
            service::write(&mut s, &frame)?;
            service::read(&mut s)
        }) {
            Ok(reply) => reply,
            Err(_) => {
                zeroize::Zeroizing::new(br#"{"ok":false,"error":"service_offline"}"#.to_vec())
            }
        };
        service::write(&mut output, &reply)?;
    }
    Ok(())
}
#[cfg(not(unix))]
fn main() {
    eprintln!("The service bridge currently supports Unix only.");
    std::process::exit(1);
}
