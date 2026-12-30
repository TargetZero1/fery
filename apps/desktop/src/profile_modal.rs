use crate::app::FeryApp;
use crate::modals_view::modal_header;
use crate::theme::{Palette, mono_font};
use crate::ui::{primary_btn, secondary_btn};
use fery_core::{AuthRef, FeryError, KeychainStore, Protocol, RemoteProfile, Result};
use gpui::{Context, FontWeight, div, prelude::*, px};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileField {
    Name,
    Host,
    Port,
    Username,
    BucketOrEndpoint,
    Root,
    Secret,
}

#[derive(Debug, Clone)]
pub struct ProfileDraft {
    pub protocol: Protocol,
    pub active_field: ProfileField,
    pub name: String,
    pub host: String,
    pub port: String,
    pub username: String,
    pub bucket_or_endpoint: String,
    pub root: String,
    pub secret: String,
    pub error: Option<String>,
    pub testing: bool,
    pub test_ok: Option<bool>,
    pub test_message: Option<String>,
}

impl Default for ProfileDraft {
    fn default() -> Self {
        Self {
            protocol: Protocol::Sftp,
            active_field: ProfileField::Name,
            name: String::new(),
            host: String::new(),
            port: "22".to_string(),
            username: String::new(),
            bucket_or_endpoint: String::new(),
            root: String::new(),
            secret: String::new(),
            error: None,
            testing: false,
            test_ok: None,
            test_message: None,
        }
    }
}

impl ProfileDraft {
    pub fn cycle_protocol(&mut self) {
        self.protocol = match self.protocol {
            Protocol::Sftp => Protocol::Ftps,
            Protocol::Ftps => Protocol::S3,
            Protocol::S3 => Protocol::R2,
            Protocol::R2 => Protocol::Minio,
            Protocol::Minio => Protocol::Gcs,
            Protocol::Gcs => Protocol::Azblob,
            Protocol::Azblob => Protocol::Webdav,
            Protocol::Webdav => Protocol::Local,
            _ => Protocol::Sftp,
        };
        self.port = self
            .protocol
            .default_port()
            .map(|p| p.to_string())
            .unwrap_or_default();
    }

    pub fn active_text_mut(&mut self) -> &mut String {
        match self.active_field {
            ProfileField::Name => &mut self.name,
            ProfileField::Host => &mut self.host,
            ProfileField::Port => &mut self.port,
            ProfileField::Username => &mut self.username,
            ProfileField::BucketOrEndpoint => &mut self.bucket_or_endpoint,
            ProfileField::Root => &mut self.root,
            ProfileField::Secret => &mut self.secret,
        }
    }

    pub fn build_profile(&self) -> Result<(RemoteProfile, Option<String>)> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(FeryError::InvalidUri {
                uri: String::new(),
                reason: "profile name is required".into(),
            });
        }
        let mut p = RemoteProfile::new(name, self.protocol);
        if !self.root.trim().is_empty() {
            p.root = Some(self.root.trim().to_string());
        }
        if !self.host.trim().is_empty() {
            p.host = Some(self.host.trim().to_string());
        }
        if !self.port.trim().is_empty() {
            let parsed = self
                .port
                .trim()
                .parse::<u16>()
                .map_err(|_| FeryError::InvalidUri {
                    uri: name.to_string(),
                    reason: "port must be a number (1-65535)".into(),
                })?;
            p.port = Some(parsed);
        }
        if !self.username.trim().is_empty() {
            p.username = Some(self.username.trim().to_string());
        }
        match self.protocol {
            Protocol::S3
            | Protocol::R2
            | Protocol::B2
            | Protocol::Minio
            | Protocol::Gcs
            | Protocol::Azblob => {
                if self.bucket_or_endpoint.trim().is_empty() {
                    return Err(FeryError::InvalidUri {
                        uri: name.to_string(),
                        reason: "bucket name is required for object storage".into(),
                    });
                }
                p.bucket = Some(self.bucket_or_endpoint.trim().to_string());
                if !self.host.trim().is_empty() {
                    p.endpoint = Some(self.host.trim().to_string());
                }
            }
            Protocol::Webdav => {
                if self.bucket_or_endpoint.trim().is_empty() && p.host.is_none() {
                    return Err(FeryError::InvalidUri {
                        uri: name.to_string(),
                        reason: "endpoint URL is required for WebDAV".into(),
                    });
                }
                if !self.bucket_or_endpoint.trim().is_empty() {
                    p.endpoint = Some(self.bucket_or_endpoint.trim().to_string());
                }
            }
            Protocol::Local => {
                let root = p.root.clone().unwrap_or_else(|| ".".to_string());
                p.root = Some(PathBuf::from(root).to_string_lossy().into_owned());
            }
            Protocol::Ftps => {
                let ca = self.bucket_or_endpoint.trim();
                if !ca.is_empty() {
                    if ca.bytes().any(|b| b < 0x20 || b == 0x7f) {
                        return Err(FeryError::InvalidUri {
                            uri: name.to_string(),
                            reason: "CA cert path cannot contain control characters".into(),
                        });
                    }
                    p.options.insert("ca_cert".to_string(), ca.to_string());
                }
            }
            Protocol::Sftp => {}
        }

        let secret = (!self.secret.is_empty()).then(|| self.secret.clone());
        if secret.is_some() {
            p.auth = AuthRef::KeychainRef {
                service: KeychainStore::default_service().to_string(),
                account: name.to_string(),
            };
        }
        Ok((p, secret))
    }
}

pub fn render_new_profile(
    draft: &ProfileDraft,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let proto_label = draft.protocol.as_str().to_uppercase();
    let masked_secret = "•".repeat(draft.secret.len().min(32));
    let bucket_label = match draft.protocol {
        Protocol::Webdav => "Endpoint URL",
        Protocol::Ftps => "CA cert PEM (optional)",
        _ => "Bucket (S3/R2/MinIO)",
    };

    div()
        .flex()
        .flex_col()
        .child(modal_header(
            "icons/plus.svg",
            "New Connection Profile",
            p,
            cx,
        ))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_secondary)
                                .child("Protocol"),
                        )
                        .child(
                            div()
                                .id("prof-proto-toggle")
                                .h(px(28.0))
                                .px_3()
                                .rounded_md()
                                .bg(p.accent_soft)
                                .flex()
                                .items_center()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.accent_text)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cycle_profile_protocol(cx);
                                }))
                                .child(format!("{proto_label} (click to switch)")),
                        ),
                )
                .child(field_row(
                    "Name",
                    &draft.name,
                    ProfileField::Name,
                    draft.active_field,
                    p,
                    cx,
                ))
                .child(field_row(
                    "Host / Endpoint",
                    &draft.host,
                    ProfileField::Host,
                    draft.active_field,
                    p,
                    cx,
                ))
                .child(field_row(
                    "Port",
                    &draft.port,
                    ProfileField::Port,
                    draft.active_field,
                    p,
                    cx,
                ))
                .child(field_row(
                    "Username",
                    &draft.username,
                    ProfileField::Username,
                    draft.active_field,
                    p,
                    cx,
                ))
                .child(field_row(
                    bucket_label,
                    &draft.bucket_or_endpoint,
                    ProfileField::BucketOrEndpoint,
                    draft.active_field,
                    p,
                    cx,
                ))
                .child(field_row(
                    "Root path",
                    &draft.root,
                    ProfileField::Root,
                    draft.active_field,
                    p,
                    cx,
                ))
                .child(field_row(
                    "Keychain secret",
                    &masked_secret,
                    ProfileField::Secret,
                    draft.active_field,
                    p,
                    cx,
                ))
                .when_some(draft.test_message.clone(), |this, msg| {
                    let ok = draft.test_ok == Some(true);
                    let (fg, bg) = if ok {
                        (p.success, p.success_soft)
                    } else {
                        (p.accent_text, p.accent_soft)
                    };
                    this.child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .bg(bg)
                            .text_xs()
                            .text_color(fg)
                            .child(msg),
                    )
                })
                .when_some(draft.error.clone(), |this, err| {
                    this.child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .bg(p.danger_soft)
                            .text_xs()
                            .text_color(p.danger)
                            .child(err),
                    )
                })
                .child(
                    div()
                        .pt_2()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(secondary_btn(
                            "prof-test",
                            if draft.testing {
                                "Testing..."
                            } else {
                                "Test Connection"
                            },
                            p,
                            cx.listener(|this, _, _, cx| this.test_new_profile_connection(cx)),
                        ))
                        .child(secondary_btn(
                            "prof-cancel",
                            "Cancel",
                            p,
                            cx.listener(|this, _, _, cx| this.close_modal(cx)),
                        ))
                        .child(primary_btn(
                            "prof-save",
                            Some("icons/shield.svg"),
                            "Save to Keychain",
                            p,
                            cx.listener(|this, _, _, cx| this.save_new_profile(cx)),
                        )),
                ),
        )
}

fn field_row(
    label: &'static str,
    value: &str,
    field: ProfileField,
    active: ProfileField,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let is_active = field == active;
    let id_tag = match field {
        ProfileField::Name => "pf-name",
        ProfileField::Host => "pf-host",
        ProfileField::Port => "pf-port",
        ProfileField::Username => "pf-user",
        ProfileField::BucketOrEndpoint => "pf-bucket",
        ProfileField::Root => "pf-root",
        ProfileField::Secret => "pf-secret",
    };

    div()
        .id(id_tag)
        .h(px(34.0))
        .px_3()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(if is_active { p.accent } else { p.border })
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_profile_field(field, cx);
        }))
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(p.text_muted)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_right()
                .overflow_hidden()
                .whitespace_nowrap()
                .font_family(mono_font())
                .text_xs()
                .text_color(if value.is_empty() {
                    p.text_muted
                } else {
                    p.text
                })
                .child(if value.is_empty() { "—" } else { value }.to_string()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_keychain_backed_profile_without_plaintext_secret() {
        let draft = ProfileDraft {
            protocol: Protocol::Sftp,
            name: "my-box".into(),
            host: "box.example.com".into(),
            port: "2222".into(),
            username: "deploy".into(),
            secret: "top-secret-pw".into(),
            ..Default::default()
        };
        let (profile, secret) = draft.build_profile().expect("valid");
        assert_eq!(secret.as_deref(), Some("top-secret-pw"));
        assert!(matches!(profile.auth, AuthRef::KeychainRef { .. }));
        let serialized = toml::to_string(&profile).expect("toml");
        assert!(!serialized.contains("top-secret-pw"));
    }

    #[test]
    fn builds_ftps_profile_with_optional_ca_cert_and_no_plaintext_secret() {
        let draft = ProfileDraft {
            protocol: Protocol::Ftps,
            name: "corp-ftps".into(),
            host: "ftps.example.com".into(),
            port: "21".into(),
            username: "deploy".into(),
            bucket_or_endpoint: "/etc/ssl/private-ca.pem".into(),
            secret: "ftps-pw".into(),
            ..Default::default()
        };
        let (profile, secret) = draft.build_profile().expect("valid ftps");
        assert_eq!(secret.as_deref(), Some("ftps-pw"));
        assert_eq!(profile.bucket, None);
        assert_eq!(
            profile.options.get("ca_cert").map(String::as_str),
            Some("/etc/ssl/private-ca.pem")
        );
        let serialized = toml::to_string(&profile).expect("toml");
        assert!(!serialized.contains("ftps-pw"));
    }
}
