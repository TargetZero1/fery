//! Hardened opt-in stdio MCP server for Fery.

pub mod jail;
pub mod protocol;
pub mod redact;
pub mod server;
pub mod tools;
pub mod transport;
mod write_tools;

pub use jail::{JailError, PathJail};
pub use redact::redact_secrets;
pub use server::{McpConfig, McpServer};
pub use transport::{serve_io, serve_stdio};
