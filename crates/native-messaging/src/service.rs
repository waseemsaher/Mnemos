//! Unix-domain transport within an owner-only runtime directory. No TCP server.
use crate::{Frame, MAX_FRAME};
use std::{
    io::{self, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, PermissionsExt},
        net::UnixStream,
    },
    path::PathBuf,
    time::Duration,
};

pub fn runtime_directory() -> io::Result<PathBuf> {
    let root = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or(io::ErrorKind::NotFound)?;
    check_directory(&root)?;
    let directory = root.join("mnemos");
    match std::fs::DirBuilder::new().mode(0o700).create(&directory) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    check_directory(&directory)?;
    Ok(directory)
}
pub fn check_directory(path: &std::path::Path) -> io::Result<()> {
    let meta = path.symlink_metadata()?;
    // SAFETY: geteuid has no preconditions or pointer arguments.
    if !path.is_absolute()
        || !meta.is_dir()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.permissions().mode() & 0o077 != 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}
pub fn read(reader: &mut impl Read) -> io::Result<Frame> {
    let mut header = [0; 4];
    reader.read_exact(&mut header)?;
    let length = u32::from_ne_bytes(header) as usize;
    if !(1..=MAX_FRAME).contains(&length) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Frame::new(vec![0; length]);
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}
pub fn write(writer: &mut impl Write, body: &[u8]) -> io::Result<()> {
    if !(1..=MAX_FRAME).contains(&body.len()) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    writer.write_all(&(body.len() as u32).to_ne_bytes())?;
    writer.write_all(body)?;
    writer.flush()
}
pub fn connect() -> io::Result<UnixStream> {
    let stream = UnixStream::connect(runtime_directory()?.join("service.sock"))?;
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    Ok(stream)
}
