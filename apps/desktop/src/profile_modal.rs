use crate::app::FeryApp;
use crate::theme::Palette;
use fery_core::{AuthRef, FeryError, KeychainStore, Protocol, RemoteProfile, Result};
use gpui::{Context, div, prelude::*, px};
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
        }
    }
}

impl ProfileDraft {
    pub fn cycle_protocol(&mut self) {
        self.protocol = match self.protocol {
            Protocol::Sftp => Protocol::S3,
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
            Protocol::Sftp | Protocol::Ftps => {}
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
        _ => "Bucket (S3/R2/MinIO)",
    };

    div()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(36.0))
                .px_4()
                .flex()
                .items_center()
                .justify_between()
                .bg(p.header_bg)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text)
                        .child("New Connection Profile"),
                )
                .child(
                    div()
                        .id("prof-modal-close")
                        .text_xs()
                        .text_color(p.text_muted)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                        .child("Esc"),
                ),
        )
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
                        .child(div().text_xs().text_color(p.text_muted).child("Protocol"))
                        .child(
                            div()
                                .id("prof-proto-toggle")
                                .px_3()
                                .py_1()
                                .rounded_sm()
                                .bg(p.accent_bg)
                                .text_xs()
                                .text_color(gpui::white())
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
                    "Keychain secret (never saved in TOML)",
                    &masked_secret,
                    ProfileField::Secret,
                    draft.active_field,
                    p,
                    cx,
                ))
                .when_some(draft.error.clone(), |this, err| {
                    this.child(div().text_xs().text_color(p.danger).child(err))
                })
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            div()
                                .id("prof-cancel")
                                .px_3()
                                .py_1()
                                .rounded_sm()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .text_xs()
                                .text_color(p.text)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                                .child("Cancel"),
                        )
                        .child(
                            div()
                                .id("prof-save")
                                .px_3()
                                .py_1()
                                .rounded_sm()
                                .bg(p.accent_bg)
                                .text_xs()
                                .text_color(gpui::white())
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.save_new_profile(cx)))
                                .child("Save Profile"),
                        ),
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
        .px_2()
        .py_1()
        .rounded_sm()
        .bg(p.surface_alt)
        .border_1()
        .border_color(if is_active { p.border_active } else { p.border })
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_profile_field(field, cx);
        }))
        .child(div().text_xs().text_color(p.text_muted).child(label))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_xs()
                .text_color(p.text)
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
}
