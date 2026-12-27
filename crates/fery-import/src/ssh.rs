//! Parser for OpenSSH `~/.ssh/config` files.

use crate::ImportResult;
use fery_core::{AuthRef, Protocol, RemoteProfile};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
struct HostBlock {
    patterns: Vec<String>,
    directives: BTreeMap<String, String>,
}

/// Parse OpenSSH client config text into `RemoteProfile` entries.
///
/// Wildcard-only `Host` blocks (such as `Host *`) are applied as defaults
/// for subsequent concrete host entries rather than emitted as standalone profiles.
pub fn parse_ssh_config(input: &str) -> ImportResult {
    let mut blocks: Vec<HostBlock> = Vec::new();
    let mut current: Option<HostBlock> = None;

    for raw_line in input.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = split_directive(line) else {
            continue;
        };
        let key_lower = key.to_ascii_lowercase();
        if key_lower == "host" {
            if let Some(prev) = current.take() {
                blocks.push(prev);
            }
            let patterns = value.split_whitespace().map(str::to_string).collect();
            current = Some(HostBlock {
                patterns,
                directives: BTreeMap::new(),
            });
        } else if let Some(block) = current.as_mut() {
            // OpenSSH uses first-match semantics per directive inside a block.
            block
                .directives
                .entry(key_lower)
                .or_insert_with(|| value.to_string());
        }
    }
    if let Some(prev) = current {
        blocks.push(prev);
    }

    let mut defaults: BTreeMap<String, String> = BTreeMap::new();
    let mut result = ImportResult::default();

    for block in blocks {
        let is_global_wildcard = block.patterns.len() == 1 && block.patterns[0] == "*";
        if is_global_wildcard {
            for (k, v) in block.directives {
                defaults.entry(k).or_insert(v);
            }
            continue;
        }

        for pattern in block.patterns {
            if pattern.contains('*') || pattern.contains('?') || pattern.starts_with('!') {
                result.warnings.push(format!(
                    "skipped wildcard/negated SSH host pattern '{pattern}'"
                ));
                continue;
            }

            let mut merged = defaults.clone();
            for (k, v) in &block.directives {
                merged.insert(k.clone(), v.clone());
            }

            let mut profile = RemoteProfile::new(pattern.clone(), Protocol::Sftp);
            profile.host = Some(
                merged
                    .get("hostname")
                    .cloned()
                    .unwrap_or_else(|| pattern.clone()),
            );
            if let Some(port_raw) = merged.get("port") {
                match port_raw.parse::<u16>() {
                    Ok(port) => profile.port = Some(port),
                    Err(_) => result
                        .warnings
                        .push(format!("invalid SSH port '{port_raw}' on host '{pattern}'")),
                }
            } else {
                profile.port = Protocol::Sftp.default_port();
            }
            profile.username = merged.get("user").cloned();

            if let Some(key_path) = merged.get("identityfile") {
                profile.auth = AuthRef::SshKeyFile {
                    path: PathBuf::from(strip_quotes(key_path)),
                };
            } else {
                profile.auth = AuthRef::SshAgent;
            }

            if let Some(jump) = merged.get("proxyjump") {
                profile
                    .options
                    .insert("proxy_jump".to_string(), jump.clone());
            }

            result.profiles.push(profile);
        }
    }

    result
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn split_directive(line: &str) -> Option<(&str, &str)> {
    let idx = line.find(|c: char| c.is_whitespace() || c == '=')?;
    let key = line[..idx].trim();
    let rest = line[idx..].trim_start_matches(|c: char| c.is_whitespace() || c == '=');
    if key.is_empty() || rest.is_empty() {
        return None;
    }
    Some((key, rest.trim()))
}

fn strip_quotes(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(value)
}
