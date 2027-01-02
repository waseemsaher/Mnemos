//! Trusted local memory engine. Never forward arbitrary requests from an untrusted client.
mod api;
pub mod automation;
mod backup;
mod data;
mod handoff;
mod memory;
mod portable;
mod privacy;
mod retrieval;
mod storage;

use rusqlite::Connection;
pub use storage::default_path;
use zeroize::Zeroizing;

/// A single unlocked account. Drop it to lock. No global state or background tasks.
pub struct Vault {
    db: Connection,
    // Required to encrypt a new independent SQLCipher snapshot.
    password: Option<Zeroizing<String>>,
}
pub use retrieval::looks_sensitive;
