//! Bounded parallel file transfer engine with optional BLAKE3 verification,
//! aggregate bandwidth throttling, and resumable transfer checkpoints.

pub mod checkpoint;
pub mod control;
pub mod engine;
pub mod glob;
pub mod hash;
pub mod sync;
pub mod throttle;

pub use checkpoint::{CompletedFile, TransferCheckpoint};
pub use control::TransferControl;
pub use engine::{TransferEngine, TransferOptions};
pub use glob::{glob_match_path, matches_any_exclude};
pub use hash::blake3_hex;
pub use sync::{SyncAction, SyncDiffItem, SyncEngine, SyncOptions, SyncPlan};
pub use throttle::BandwidthLimiter;
