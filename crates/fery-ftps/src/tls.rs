//! `rustls` (`ring`) client TLS configuration with deterministic session resumption cache.

use fery_core::{FeryError, Result};
use std::path::Path;
use std::sync::Arc;
use suppaftp::tokio_rustls::rustls::client::ClientSessionMemoryCache;
use suppaftp::tokio_rustls::rustls::pki_types::CertificateDer;
use suppaftp::tokio_rustls::rustls::pki_types::pem::PemObject;
use suppaftp::tokio_rustls::rustls::{ClientConfig, RootCertStore, crypto};

/// Number of TLS sessions retained per client config so passive data channels resume reliably.
const SESSION_CACHE_CAPACITY: usize = 64;

/// Build a `rustls::ClientConfig` backed by `ring` with OS trust roots, optional custom CA PEM
/// certificates, and an explicit in-memory session cache for FTPS data-channel TLS reuse.
pub fn build_tls_config(ca_pem_path: Option<&Path>) -> Result<Arc<ClientConfig>> {
    let mut roots = RootCertStore::empty();

    let native = rustls_native_certs::load_native_certs();
    for cert in native.certs {
        let _ = roots.add(cert);
    }

    if let Some(pem_path) = ca_pem_path {
        let pem_bytes = std::fs::read(pem_path).map_err(|err| {
            FeryError::backend("ftps", format!("failed to read CA bundle: {err}"))
        })?;
        let mut added = 0usize;
        for item in CertificateDer::pem_slice_iter(&pem_bytes) {
            let cert = item.map_err(|err| {
                FeryError::backend(
                    "ftps",
                    format!("invalid PEM certificate in CA bundle: {err}"),
                )
            })?;
            roots.add(cert).map_err(|err| {
                FeryError::backend("ftps", format!("failed to add CA cert: {err}"))
            })?;
            added += 1;
        }
        if added == 0 {
            return Err(FeryError::backend(
                "ftps",
                "CA bundle contains no PEM certificates",
            ));
        }
    }

    if roots.is_empty() {
        return Err(FeryError::backend(
            "ftps",
            "no trusted root certificates loaded; configure a custom CA PEM bundle",
        ));
    }

    // ADR 005: Keep ring to reuse the locked crypto backend and avoid aws-lc-rs CMake/NASM on Windows.
    #[allow(deprecated)]
    let provider = Arc::new(crypto::ring::default_provider());
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|err| FeryError::backend("ftps", format!("TLS version setup failed: {err}")))?
        .with_root_certificates(roots)
        .with_no_client_auth();

    // Shared across control and data sockets so vsftpd/Pure-FTPd session reuse checks pass.
    config.resumption = suppaftp::tokio_rustls::rustls::client::Resumption::store(Arc::new(
        ClientSessionMemoryCache::new(SESSION_CACHE_CAPACITY),
    ));

    Ok(Arc::new(config))
}
