//! Parser for FileZilla `sitemanager.xml` exports (strips all passwords).

use crate::ImportResult;
use fery_core::{AuthRef, FeryError, Protocol, RemoteProfile, Result};
use quick_xml::Reader;
use quick_xml::events::Event;

#[derive(Default)]
struct ServerDraft {
    name: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    protocol_id: Option<u8>,
    username: Option<String>,
    had_password: bool,
    remote_dir: Option<String>,
}

/// Parse FileZilla Site Manager XML into secret-free `RemoteProfile` entries.
///
/// Any `<Pass>` element encountered is intentionally discarded and logged as a warning.
pub fn parse_filezilla_xml(input: &str) -> Result<ImportResult> {
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(true);

    let mut result = ImportResult::default();
    let mut active_server: Option<ServerDraft> = None;
    let mut current_tag: Option<String> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "Server" {
                    active_server = Some(ServerDraft::default());
                } else if active_server.is_some() {
                    if tag == "Pass"
                        && let Some(draft) = active_server.as_mut()
                    {
                        draft.had_password = true;
                    }
                    current_tag = Some(tag);
                }
            }
            Ok(Event::Text(e)) => {
                if let (Some(draft), Some(tag)) = (active_server.as_mut(), current_tag.as_deref()) {
                    let text = e
                        .unescape()
                        .map_err(|err| FeryError::Serialization(err.to_string()))?
                        .into_owned();
                    apply_field(draft, tag, &text);
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "Server"
                    && let Some(draft) = active_server.take()
                {
                    finalize_server(draft, &mut result);
                }
                current_tag = None;
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(FeryError::Serialization(err.to_string())),
            _ => {}
        }
        buf.clear();
    }

    Ok(result)
}

fn apply_field(draft: &mut ServerDraft, tag: &str, text: &str) {
    match tag {
        "Name" => draft.name = Some(text.to_string()),
        "Host" => draft.host = Some(text.to_string()),
        "Port" => draft.port = text.parse::<u16>().ok(),
        "Protocol" => draft.protocol_id = text.parse::<u8>().ok(),
        "User" => draft.username = Some(text.to_string()),
        "RemoteDir" => draft.remote_dir = Some(text.to_string()),
        "Pass" if !text.is_empty() => {
            draft.had_password = true;
        }
        _ => {}
    }
}

fn finalize_server(draft: ServerDraft, result: &mut ImportResult) {
    let Some(host) = draft.host.filter(|h| !h.is_empty()) else {
        result
            .warnings
            .push("skipped FileZilla server entry without a host".to_string());
        return;
    };

    let name = draft.name.unwrap_or_else(|| host.clone());
    let (protocol, proto_note) = map_protocol(draft.protocol_id);
    if let Some(note) = proto_note {
        result.warnings.push(format!("{name}: {note}"));
    }

    if draft.had_password {
        result.warnings.push(format!(
            "{name}: stripped embedded FileZilla password — configure AuthRef or OS keychain instead"
        ));
    }

    let mut profile = RemoteProfile::new(name, protocol);
    profile.host = Some(host);
    profile.port = draft.port.or_else(|| protocol.default_port());
    profile.username = draft.username;
    profile.auth = match protocol {
        Protocol::Sftp => AuthRef::SshAgent,
        _ => AuthRef::None,
    };
    if let Some(raw_dir) = draft.remote_dir {
        profile.root = Some(decode_filezilla_remote_dir(&raw_dir));
    }

    result.profiles.push(profile);
}

fn map_protocol(code: Option<u8>) -> (Protocol, Option<&'static str>) {
    match code {
        Some(1) => (Protocol::Sftp, None),
        Some(0) | Some(3) | Some(4) => (
            Protocol::Ftps,
            Some("mapped legacy FTP/FTPS entry to ftps; verify TLS settings"),
        ),
        Some(8) => (Protocol::S3, None),
        Some(11) | Some(12) => (Protocol::Webdav, None),
        _ => (
            Protocol::Sftp,
            Some("unknown FileZilla protocol code; defaulted to sftp"),
        ),
    }
}

/// Decode FileZilla length-prefixed path encoding (e.g., `"1 0 3 var 3 www"` -> `"/var/www"`).
fn decode_filezilla_remote_dir(raw: &str) -> String {
    let mut parts = raw.split_whitespace();
    let Some(_kind) = parts.next() else {
        return raw.to_string();
    };
    let Some(prefix_len_raw) = parts.next() else {
        return raw.to_string();
    };
    if prefix_len_raw.parse::<usize>().is_err() {
        return raw.to_string();
    }

    let mut segments = Vec::new();
    while let Some(len_str) = parts.next() {
        if len_str.parse::<usize>().is_err() {
            return raw.to_string();
        }
        if let Some(seg) = parts.next() {
            segments.push(seg);
        }
    }
    if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    }
}
