//! `StorageBackend` implementation powered by Apache OpenDAL.

use crate::cache::MetadataCache;
use async_trait::async_trait;
use bytes::Bytes;
use fery_core::{Entry, EntryKind, FeryError, Result, StorageBackend};
use opendal::services::{Azblob, Fs, Gcs, S3, Webdav};
use opendal::{EntryMode, Metadata, Operator};
use std::path::Path;

/// Configuration for S3 and S3-compatible stores (Cloudflare R2, Backblaze B2, MinIO).
#[derive(Debug, Clone)]
pub struct S3Config {
    pub bucket: String,
    pub region: Option<String>,
    pub endpoint: Option<String>,
    pub root: Option<String>,
    pub access_key_id: Option<String>,
    pub secret_access_key: Option<String>,
}

/// Configuration for WebDAV endpoints (Nextcloud, ownCloud, nginx DAV).
#[derive(Debug, Clone)]
pub struct WebdavConfig {
    pub endpoint: String,
    pub root: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
}

/// Configuration for Google Cloud Storage buckets.
#[derive(Debug, Clone)]
pub struct GcsConfig {
    pub bucket: String,
    pub root: Option<String>,
    pub endpoint: Option<String>,
    pub credential: Option<String>,
    pub credential_path: Option<String>,
}

/// Configuration for Azure Blob Storage containers.
#[derive(Debug, Clone)]
pub struct AzblobConfig {
    pub container: String,
    pub root: Option<String>,
    pub endpoint: Option<String>,
    pub account_name: Option<String>,
    pub account_key: Option<String>,
}

/// Unified cloud/local storage backend wrapping an OpenDAL `Operator` + `MetadataCache`.
#[derive(Clone)]
pub struct CloudBackend {
    name: String,
    op: Operator,
    cache: MetadataCache,
}

impl CloudBackend {
    /// Wrap an existing OpenDAL operator with default metadata caching.
    pub fn from_operator(name: impl Into<String>, op: Operator) -> Self {
        Self {
            name: name.into(),
            op,
            cache: MetadataCache::default(),
        }
    }

    /// Construct a local filesystem backend rooted at `root`.
    pub fn local(root: impl AsRef<Path>) -> Result<Self> {
        let root_str = root.as_ref().to_string_lossy().into_owned();
        let builder = Fs::default().root(&root_str);
        let op = Operator::new(builder).map_err(|e| FeryError::backend("local", e.to_string()))?;
        Ok(Self::from_operator("local", op))
    }

    /// Construct an S3 / R2 / B2 / MinIO backend.
    pub fn s3(name: impl Into<String>, cfg: S3Config) -> Result<Self> {
        let backend_name = name.into();
        let mut builder = S3::default().bucket(&cfg.bucket);
        if let Some(region) = &cfg.region {
            builder = builder.region(region);
        }
        if let Some(endpoint) = &cfg.endpoint {
            builder = builder.endpoint(endpoint);
        }
        if let Some(root) = &cfg.root {
            builder = builder.root(root);
        }
        if let Some(ak) = &cfg.access_key_id {
            builder = builder.access_key_id(ak);
        }
        if let Some(sk) = &cfg.secret_access_key {
            builder = builder.secret_access_key(sk);
        }
        let op =
            Operator::new(builder).map_err(|e| FeryError::backend(&backend_name, e.to_string()))?;
        Ok(Self::from_operator(backend_name, op))
    }

    /// Construct a WebDAV backend.
    pub fn webdav(cfg: WebdavConfig) -> Result<Self> {
        let mut builder = Webdav::default().endpoint(&cfg.endpoint);
        if let Some(root) = &cfg.root {
            builder = builder.root(root);
        }
        if let Some(user) = &cfg.username {
            builder = builder.username(user);
        }
        if let Some(pass) = &cfg.password {
            builder = builder.password(pass);
        }
        let op = Operator::new(builder).map_err(|e| FeryError::backend("webdav", e.to_string()))?;
        Ok(Self::from_operator("webdav", op))
    }

    pub fn gcs(cfg: GcsConfig) -> Result<Self> {
        let mut builder = Gcs::default().bucket(&cfg.bucket);
        if let Some(root) = &cfg.root {
            builder = builder.root(root);
        }
        if let Some(endpoint) = &cfg.endpoint {
            builder = builder.endpoint(endpoint);
        }
        if let Some(cred) = &cfg.credential {
            builder = builder.credential(cred);
        }
        if let Some(cred_path) = &cfg.credential_path {
            builder = builder.credential_path(cred_path);
        }
        let op = Operator::new(builder).map_err(|e| FeryError::backend("gcs", e.to_string()))?;
        Ok(Self::from_operator("gcs", op))
    }

    pub fn azblob(cfg: AzblobConfig) -> Result<Self> {
        let mut builder = Azblob::default().container(&cfg.container);
        if let Some(root) = &cfg.root {
            builder = builder.root(root);
        }
        if let Some(endpoint) = &cfg.endpoint {
            builder = builder.endpoint(endpoint);
        }
        if let Some(name) = &cfg.account_name {
            builder = builder.account_name(name);
        }
        if let Some(key) = &cfg.account_key {
            builder = builder.account_key(key);
        }
        let op = Operator::new(builder).map_err(|e| FeryError::backend("azblob", e.to_string()))?;
        Ok(Self::from_operator("azblob", op))
    }

    pub fn cache(&self) -> &MetadataCache {
        &self.cache
    }

    fn normalize_key(path: &str) -> String {
        path.trim().trim_start_matches('/').replace('\\', "/")
    }

    fn normalize_dir_key(path: &str) -> String {
        let key = Self::normalize_key(path);
        if key.is_empty() {
            String::new()
        } else if key.ends_with('/') {
            key
        } else {
            format!("{key}/")
        }
    }

    fn entry_from_meta(path: &str, meta: &Metadata) -> Entry {
        let trimmed = path.trim_end_matches('/');
        let name = trimmed
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(trimmed)
            .to_string();
        let kind = match meta.mode() {
            EntryMode::FILE => EntryKind::File,
            EntryMode::DIR => EntryKind::Dir,
            EntryMode::Unknown => EntryKind::Other,
        };
        let modified_epoch_secs = meta.last_modified().map(|ts| ts.into_inner().as_second());
        Entry {
            path: path.to_string(),
            name,
            kind,
            size: meta.content_length(),
            modified_epoch_secs,
            etag: meta.etag().map(str::to_string),
        }
    }
}

#[async_trait]
impl StorageBackend for CloudBackend {
    fn backend_name(&self) -> &str {
        &self.name
    }

    async fn list(&self, path: &str) -> Result<Vec<Entry>> {
        let dir_key = Self::normalize_dir_key(path);
        let cache_key = dir_key.trim_end_matches('/').to_string();
        if let Some(cached) = self.cache.get_list(&cache_key).await {
            return Ok(cached);
        }

        let target = if dir_key.is_empty() { "/" } else { &dir_key };
        let raw_entries = self
            .op
            .list(target)
            .await
            .map_err(|e| FeryError::backend(&self.name, e.to_string()))?;

        let mut entries = Vec::with_capacity(raw_entries.len());
        for item in raw_entries {
            let item_path = Self::normalize_key(item.path());
            if item_path.is_empty() || item_path == dir_key {
                continue;
            }
            let entry = Self::entry_from_meta(&item_path, item.metadata());
            self.cache.put_stat(item_path, entry.clone()).await;
            entries.push(entry);
        }

        self.cache.put_list(cache_key, entries.clone()).await;
        Ok(entries)
    }

    async fn stat(&self, path: &str) -> Result<Entry> {
        let key = Self::normalize_key(path);
        if let Some(cached) = self.cache.get_stat(&key).await {
            return Ok(cached);
        }
        let target = if key.is_empty() { "/" } else { &key };
        let meta = self
            .op
            .stat(target)
            .await
            .map_err(|e| FeryError::backend(&self.name, e.to_string()))?;
        let entry = Self::entry_from_meta(&key, &meta);
        self.cache.put_stat(key, entry.clone()).await;
        Ok(entry)
    }

    async fn read_bytes(&self, path: &str) -> Result<Bytes> {
        let key = Self::normalize_key(path);
        let buf = self
            .op
            .read(&key)
            .await
            .map_err(|e| FeryError::backend(&self.name, e.to_string()))?;
        Ok(buf.to_bytes())
    }

    async fn write_bytes(&self, path: &str, data: Bytes) -> Result<()> {
        let key = Self::normalize_key(path);
        self.op
            .write(&key, data)
            .await
            .map_err(|e| FeryError::backend(&self.name, e.to_string()))?;
        self.cache.invalidate_path(&key).await;
        Ok(())
    }

    async fn mkdir(&self, path: &str) -> Result<()> {
        let dir_key = Self::normalize_dir_key(path);
        if dir_key.is_empty() {
            return Ok(());
        }
        self.op
            .create_dir(&dir_key)
            .await
            .map_err(|e| FeryError::backend(&self.name, e.to_string()))?;
        self.cache.invalidate_path(&dir_key).await;
        Ok(())
    }

    async fn delete(&self, path: &str) -> Result<()> {
        let key = Self::normalize_key(path);
        self.op
            .delete(&key)
            .await
            .map_err(|e| FeryError::backend(&self.name, e.to_string()))?;
        self.cache.invalidate_path(&key).await;
        Ok(())
    }
}
