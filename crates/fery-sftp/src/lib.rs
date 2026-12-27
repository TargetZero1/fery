//! Pure-Rust SSH/SFTP backend using `russh` + `russh-sftp`.

pub mod client;
pub mod config;

pub use client::SftpBackend;
pub use config::{HostKeyPolicy, SftpAuth, SftpConfig, normalize_remote_path};
