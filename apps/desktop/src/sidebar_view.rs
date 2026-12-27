use crate::app::FeryApp;
use crate::connect::{PaneSource, default_local_root};
use crate::icons::icon;
use crate::theme::{Palette, mono_font};
use crate::ui::{icon_btn, proto_badge};
use fery_core::Protocol;
use gpui::{Context, FontWeight, div, prelude::*, px};

pub fn render_sidebar(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    let profiles = app.profiles.clone();
    let active_pane_lbl = if app.active_pane == 0 {
        "LEFT"
    } else {
        "RIGHT"
    };

    div()
        .w(px(236.0))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .bg(p.sidebar_bg)
        .border_r_1()
        .border_color(p.border)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .p_3()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .px_2()
                                .pb_1()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(section_label("LOCATIONS", p))
                                .child(
                                    div()
                                        .font_family(mono_font())
                                        .text_size(px(10.0))
                                        .text_color(p.accent_text)
                                        .child(active_pane_lbl),
                                ),
                        )
                        .child(
                            div()
                                .id("sidebar-local-home")
                                .h(px(32.0))
                                .px_2()
                                .rounded_md()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.surface_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let pane = this.active_pane;
                                    this.connect_pane(
                                        pane,
                                        PaneSource::Local(default_local_root()),
                                        cx,
                                    );
                                }))
                                .child(icon("icons/home.svg", 15.0, p.text_secondary))
                                .child("Local Home"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .px_2()
                                .pb_0p5()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(section_label("CONNECTIONS", p))
                                .child(icon_btn(
                                    "sidebar-new-profile",
                                    "icons/plus.svg",
                                    p.text_secondary,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.open_new_profile_modal(cx);
                                    }),
                                )),
                        )
                        .when(profiles.is_empty(), |this| {
                            this.child(
                                div()
                                    .px_2()
                                    .py_3()
                                    .rounded_md()
                                    .bg(p.surface_hover)
                                    .text_size(px(11.5))
                                    .text_color(p.text_muted)
                                    .child("No saved connections yet. Import SSH, AWS, or FileZilla configs below."),
                            )
                        })
                        .children(profiles.into_iter().enumerate().map(|(idx, profile)| {
                            let badge = match profile.protocol {
                                Protocol::Local => "LOCAL",
                                Protocol::Sftp => "SFTP",
                                Protocol::S3 => "S3",
                                Protocol::R2 => "R2",
                                Protocol::B2 => "B2",
                                Protocol::Minio => "MINIO",
                                Protocol::Gcs => "GCS",
                                Protocol::Azblob => "AZBLOB",
                                Protocol::Webdav => "DAV",
                                Protocol::Ftps => "FTPS",
                            };
                            let proto_icon = match profile.protocol {
                                Protocol::Sftp => "icons/server.svg",
                                Protocol::Local => "icons/hard-drive.svg",
                                _ => "icons/cloud.svg",
                            };
                            let (fg, _) = p.protocol_color(badge);
                            let name = profile.name.clone();
                            let subtitle = profile
                                .bucket
                                .clone()
                                .or_else(|| profile.host.clone())
                                .unwrap_or_default();
                            let name_for_del = profile.name.clone();
                            let src = PaneSource::Profile(Box::new(profile));

                            div()
                                .px_2()
                                .py_1p5()
                                .rounded_md()
                                .flex()
                                .items_center()
                                .gap_2()
                                .hover(move |s| s.bg(p.surface_hover))
                                .child(
                                    div()
                                        .id(("prof-open", idx))
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let pane = this.active_pane;
                                            this.connect_pane(pane, src.clone(), cx);
                                        }))
                                        .child(icon(proto_icon, 15.0, fg))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_1p5()
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(p.text)
                                                                .child(name),
                                                        )
                                                        .child(proto_badge(badge, p)),
                                                )
                                                .when(!subtitle.is_empty(), |this| {
                                                    this.child(
                                                        div()
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .font_family(mono_font())
                                                            .text_size(px(10.5))
                                                            .text_color(p.text_muted)
                                                            .child(subtitle),
                                                    )
                                                }),
                                        ),
                                )
                                .child(icon_btn(
                                    ("prof-del", idx),
                                    "icons/x.svg",
                                    p.text_muted,
                                    p,
                                    cx.listener(move |this, _, _, cx| {
                                        this.remove_profile(&name_for_del, cx);
                                    }),
                                ))
                        })),
                ),
        )
        .child(
            div()
                .p_3()
                .border_t_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .id("sidebar-import-btn")
                        .h(px(32.0))
                        .px_3()
                        .rounded_md()
                        .bg(p.accent_soft)
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.accent).text_color(gpui::white()))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_importer_modal(cx);
                        }))
                        .child(icon("icons/download.svg", 14.0, p.accent_text))
                        .child("Import Profiles"),
                )
                .child(
                    div()
                        .px_1()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(icon("icons/shield.svg", 12.0, p.success))
                        .child("Keychain & AuthRef only"),
                ),
        )
}

fn section_label(label: &'static str, p: Palette) -> impl IntoElement {
    div()
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_muted)
        .child(label)
}
