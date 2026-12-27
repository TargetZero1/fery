//! Bounded parallel file transfer engine with optional BLAKE3 verification.

pub mod control;
pub mod engine;
pub mod hash;
pub mod sync;

pub use control::TransferControl;
pub use engine::{TransferEngine, TransferOptions};
pub use hash::blake3_hex;
pub use sync::{SyncAction, SyncDiffItem, SyncEngine, SyncOptions, SyncPlan};
