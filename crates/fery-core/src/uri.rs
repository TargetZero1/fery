//! Unified URI parser for local paths, saved profiles, and remote storage targets.

use crate::error::{FeryError, Result};
use crate::model::Protocol;
use std::fmt;

/// Parsed Fery location URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeryUri {
    Local {
        path: String,
    },
    Profile {
        name: String,
        path: String,
    },
    Remote {
        protocol: Protocol,
        username: Option<String>,
        host: String,
        port: Option<u16>,
        path: String,
    },
}

impl FeryUri {
    /// Parse a Fery URI string or fall back to treating plain strings as local paths.
    pub fn parse(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(FeryError::InvalidUri {
                uri: raw.to_string(),
                reason: "empty URI".to_string(),
            });
        }

        // Preserve Windows drive paths like `C:\foo` or `C:/foo` as local paths.
        if is_windows_drive_path(trimmed) {
            return Ok(Self::Local {
                path: trimmed.to_string(),
            });
        }

        let Some((scheme, rest)) = trimmed.split_once("://") else {
            return Ok(Self::Local {
                path: trimmed.to_string(),
            });
        };

        let scheme_lower = scheme.to_ascii_lowercase();
        match scheme_lower.as_str() {
            "local" => Ok(Self::Local {
                path: rest.to_string(),
            }),
            "profile" => parse_profile_uri(raw, rest),
            "sftp" => parse_remote_uri(raw, Protocol::Sftp, rest),
            "s3" => parse_remote_uri(raw, Protocol::S3, rest),
            "r2" => parse_remote_uri(raw, Protocol::R2, rest),
            "b2" => parse_remote_uri(raw, Protocol::B2, rest),
            "minio" => parse_remote_uri(raw, Protocol::Minio, rest),
            "gcs" => parse_remote_uri(raw, Protocol::Gcs, rest),
            "azblob" => parse_remote_uri(raw, Protocol::Azblob, rest),
            "webdav" => parse_remote_uri(raw, Protocol::Webdav, rest),
            "ftps" => parse_remote_uri(raw, Protocol::Ftps, rest),
            _ => Err(FeryError::InvalidUri {
                uri: raw.to_string(),
                reason: format!("unsupported scheme '{scheme}'"),
            }),
        }
    }

    pub fn path(&self) -> &str {
        match self {
            Self::Local { path } | Self::Profile { path, .. } | Self::Remote { path, .. } => path,
        }
    }
}

fn is_windows_drive_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn parse_profile_uri(raw: &str, rest: &str) -> Result<FeryUri> {
    let (name, path) = match rest.split_once('/') {
        Some((n, p)) => (n, p.to_string()),
        None => (rest, String::new()),
    };
    if name.is_empty() {
        return Err(FeryError::InvalidUri {
            uri: raw.to_string(),
            reason: "profile name cannot be empty".to_string(),
        });
    }
    Ok(FeryUri::Profile {
        name: name.to_string(),
        path,
    })
}

fn parse_remote_uri(raw: &str, protocol: Protocol, rest: &str) -> Result<FeryUri> {
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) => (a, p.to_string()),
        None => (rest, String::new()),
    };
    if authority.is_empty() {
        return Err(FeryError::InvalidUri {
            uri: raw.to_string(),
            reason: "missing host or bucket".to_string(),
        });
    }

    let (username, host_port) = match authority.rsplit_once('@') {
        Some((u, hp)) if !u.is_empty() => (Some(u.to_string()), hp),
        Some((_, _)) => {
            return Err(FeryError::InvalidUri {
                uri: raw.to_string(),
                reason: "empty username before '@'".to_string(),
            });
        }
        None => (None, authority),
    };

    let (host, port) = parse_host_port(raw, host_port)?;
    if host.is_empty() {
        return Err(FeryError::InvalidUri {
            uri: raw.to_string(),
            reason: "host or bucket cannot be empty".to_string(),
        });
    }

    Ok(FeryUri::Remote {
        protocol,
        username,
        host,
        port,
        path,
    })
}

fn parse_host_port(raw: &str, host_port: &str) -> Result<(String, Option<u16>)> {
    if let Some(bracketed) = host_port.strip_prefix('[') {
        let Some((ipv6, tail)) = bracketed.split_once(']') else {
            return Err(FeryError::InvalidUri {
                uri: raw.to_string(),
                reason: "unclosed IPv6 bracket".to_string(),
            });
        };
        let port = if let Some(port_str) = tail.strip_prefix(':') {
            Some(parse_port(raw, port_str)?)
        } else if tail.is_empty() {
            None
        } else {
            return Err(FeryError::InvalidUri {
                uri: raw.to_string(),
                reason: "invalid characters after IPv6 host".to_string(),
            });
        };
        return Ok((ipv6.to_string(), port));
    }

    match host_port.rsplit_once(':') {
        Some((h, port_str)) => Ok((h.to_string(), Some(parse_port(raw, port_str)?))),
        None => Ok((host_port.to_string(), None)),
    }
}

fn parse_port(raw: &str, port_str: &str) -> Result<u16> {
    port_str.parse::<u16>().map_err(|_| FeryError::InvalidUri {
        uri: raw.to_string(),
        reason: format!("invalid port '{port_str}'"),
    })
}

impl fmt::Display for FeryUri {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local { path } => write!(f, "local://{path}"),
            Self::Profile { name, path } => {
                if path.is_empty() {
                    write!(f, "profile://{name}")
                } else {
                    write!(f, "profile://{name}/{path}")
                }
            }
            Self::Remote {
                protocol,
                username,
                host,
                port,
                path,
            } => {
                write!(f, "{protocol}://")?;
                if let Some(user) = username {
                    write!(f, "{user}@")?;
                }
                write!(f, "{host}")?;
                if let Some(p) = port {
                    write!(f, ":{p}")?;
                }
                if !path.is_empty() {
                    write!(f, "/{path}")?;
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_supported_schemes() {
        assert_eq!(
            FeryUri::parse("sftp://deploy@example.com:2222/var/www").expect("sftp"),
            FeryUri::Remote {
                protocol: Protocol::Sftp,
                username: Some("deploy".to_string()),
                host: "example.com".to_string(),
                port: Some(2222),
                path: "var/www".to_string(),
            }
        );

        assert_eq!(
            FeryUri::parse("r2://assets/images/logo.png").expect("r2"),
            FeryUri::Remote {
                protocol: Protocol::R2,
                username: None,
                host: "assets".to_string(),
                port: None,
                path: "images/logo.png".to_string(),
            }
        );

        assert_eq!(
            FeryUri::parse("gcs://my-bucket/backups/2026").expect("gcs"),
            FeryUri::Remote {
                protocol: Protocol::Gcs,
                username: None,
                host: "my-bucket".to_string(),
                port: None,
                path: "backups/2026".to_string(),
            }
        );

        assert_eq!(
            FeryUri::parse("azblob://container/logs/app.log").expect("azblob"),
            FeryUri::Remote {
                protocol: Protocol::Azblob,
                username: None,
                host: "container".to_string(),
                port: None,
                path: "logs/app.log".to_string(),
            }
        );

        assert_eq!(
            FeryUri::parse("profile://prod-web/etc/nginx").expect("profile"),
            FeryUri::Profile {
                name: "prod-web".to_string(),
                path: "etc/nginx".to_string(),
            }
        );

        assert_eq!(
            FeryUri::parse("C:\\Users\\demo\\file.txt").expect("win path"),
            FeryUri::Local {
                path: "C:\\Users\\demo\\file.txt".to_string(),
            }
        );
    }

    #[test]
    fn rejects_invalid_uris() {
        assert!(FeryUri::parse("").is_err());
        assert!(FeryUri::parse("ftp://example.com").is_err());
        assert!(FeryUri::parse("sftp://@example.com").is_err());
        assert!(FeryUri::parse("sftp://example.com:99999").is_err());
        assert!(FeryUri::parse("profile://").is_err());
    }
}
