//! Pure-Rust explicit FTPS (`AUTH TLS` + `PROT P`) client backed by `suppaftp` and `rustls` (`ring`).
//!
//! Uses a shared `rustls::ClientConfig` session cache across control and data sockets so strict
//! servers (`vsftpd` `require_ssl_reuse=YES`, hardened `Pure-FTPd`) can resume the control
//! channel's TLS session on passive data connections.

mod client;
mod config;
mod listing;
mod tls;

pub use client::FtpsBackend;
pub use config::{FtpsConfig, normalize_ftps_path};
pub use listing::parse_listing_lines;
pub use tls::build_tls_config;
