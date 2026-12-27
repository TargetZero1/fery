//! Core domain types, URI parsing, storage trait, and safe local I/O for Fery.

pub mod atomic;
pub mod backend;
pub mod error;
pub mod keychain;
pub mod model;
pub mod store;
pub mod uri;

pub use atomic::{sanitize_rel_path, write_atomic};
pub use backend::StorageBackend;
pub use error::{FeryError, Result};
pub use keychain::KeychainStore;
pub use model::{
    AuthRef, Entry, EntryKind, Protocol, RemoteProfile, TransferProgress, TransferSummary,
};
pub use store::ProfileStore;
pub use uri::FeryUri;
