//! Shared strict native protocol for a per-port host and the optional local service.
mod origins;
mod protocol;
pub use origins::allowed;
pub use protocol::Session;
pub const MAX_FRAME: usize = 900 * 1024;
pub type Frame = zeroize::Zeroizing<Vec<u8>>;
#[cfg(unix)]
pub mod service;
