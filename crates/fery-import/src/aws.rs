//! Parser for AWS `~/.aws/config` and `~/.aws/credentials` INI files.

use crate::ImportResult;
use fery_core::{AuthRef, Protocol, RemoteProfile};
use std::collections::{BTreeMap, BTreeSet};

/// Parse AWS config + credentials INI contents into secret-free `RemoteProfile` entries.
///
/// Secret keys in `credentials` are never copied into profiles; instead, profiles
/// reference `AuthRef::AwsProfile { profile }`.
pub fn parse_aws_files(config_raw: &str, credentials_raw: &str) -> ImportResult {
    let config_sections = parse_ini_sections(config_raw);
    let cred_sections = parse_ini_sections(credentials_raw);

    let mut names = BTreeSet::new();
    let mut normalized_cfg: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (section, kv) in config_sections {
        let name = section
            .strip_prefix("profile ")
            .unwrap_or(section.as_str())
            .trim()
            .to_string();
        if !name.is_empty() {
            names.insert(name.clone());
            normalized_cfg.insert(name, kv);
        }
    }
    for section in cred_sections.keys() {
        let name = section.trim().to_string();
        if !name.is_empty() {
            names.insert(name);
        }
    }

    let mut result = ImportResult::default();
    for name in names {
        let kv = normalized_cfg.get(&name);
        let endpoint = kv.and_then(|m| m.get("endpoint_url").cloned());
        let region = kv.and_then(|m| m.get("region").cloned());

        let protocol = detect_s3_compatible_protocol(endpoint.as_deref());
        let mut profile = RemoteProfile::new(format!("aws-{name}"), protocol);
        profile.region = region;
        profile.endpoint = endpoint;
        profile.auth = AuthRef::AwsProfile {
            profile: name.clone(),
        };

        if cred_sections.contains_key(&name) {
            result.warnings.push(format!(
                "AWS profile '{name}' references credentials file (secrets not copied into Fery)"
            ));
        }

        result.profiles.push(profile);
    }

    result
}

fn detect_s3_compatible_protocol(endpoint: Option<&str>) -> Protocol {
    let Some(ep) = endpoint else {
        return Protocol::S3;
    };
    let lower = ep.to_ascii_lowercase();
    if lower.contains("r2.cloudflarestorage.com") {
        Protocol::R2
    } else if lower.contains("backblazeb2.com") {
        Protocol::B2
    } else if lower.contains("127.0.0.1") || lower.contains("localhost") || lower.contains("minio")
    {
        Protocol::Minio
    } else {
        Protocol::S3
    }
}

fn parse_ini_sections(input: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut current: Option<String> = None;

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let name = header.trim().to_string();
            sections.entry(name.clone()).or_default();
            current = Some(name);
            continue;
        }
        if let (Some(section), Some((key, value))) = (current.as_deref(), line.split_once('=')) {
            sections
                .entry(section.to_string())
                .or_default()
                .insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    sections
}
