//! OpenDAL-backed cloud and local filesystem backend with TTL/LRU metadata caching.

pub mod backend;
pub mod cache;

pub use backend::{AzblobConfig, CloudBackend, GcsConfig, S3Config, WebdavConfig};
pub use cache::MetadataCache;
