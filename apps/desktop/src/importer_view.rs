use crate::app::FeryApp;
use crate::icons::icon;
use crate::modals_view::modal_header;
use crate::theme::{Palette, mono_font};
use crate::ui::{primary_btn, proto_badge, secondary_btn};
use fery_core::Protocol;
use gpui::{Context, FontWeight, div, prelude::*, px};

pub fn render_importer(
    res: &fery_import::ImportResult,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let profiles = res.profiles.clone();
    let warnings = res.warnings.clone();
    let count = profiles.len();

    div()
        .flex()
        .flex_col()
        .child(modal_header("icons/download.svg", "Import Profiles", p, cx))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child(format!(
                            "Discovered {count} connection(s) from SSH, AWS, and FileZilla configs. Embedded passwords are stripped and never stored."
                        )),
                )
                .when(count == 0, |this| {
                    this.child(
                        div()
                            .p_4()
                            .rounded_lg()
                            .bg(p.surface_hover)
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(
                                "No local ~/.ssh/config, ~/.aws/config, or FileZilla XML entries found.",
                            ),
                    )
                })
                .when(!profiles.is_empty(), |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .children(profiles.iter().take(8).map(|prof| {
                                let badge = match prof.protocol {
                                    Protocol::Sftp => "SFTP",
                                    Protocol::S3 => "S3",
                                    Protocol::R2 => "R2",
                                    Protocol::B2 => "B2",
                                    Protocol::Minio => "MINIO",
                                    Protocol::Gcs => "GCS",
                                    Protocol::Azblob => "AZBLOB",
                                    Protocol::Webdav => "DAV",
                                    Protocol::Ftps => "FTPS",
                                    Protocol::Local => "LOCAL",
                                };
                                let target = prof
                                    .host
                                    .clone()
                                    .or_else(|| prof.bucket.clone())
                                    .unwrap_or_default();
                                div()
                                    .px_3()
                                    .py_2()
                                    .rounded_lg()
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(proto_badge(badge, p))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.text)
                                                    .child(prof.name.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .font_family(mono_font())
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child(target),
                                    )
                            })),
                    )
                })
                .when(!warnings.is_empty(), |this| {
                    this.child(
                        div()
                            .p_3()
                            .rounded_lg()
                            .bg(p.warn_soft)
                            .border_1()
                            .border_color(p.warn)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(warnings.iter().take(5).map(|w| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(px(11.5))
                                    .text_color(p.warn)
                                    .child(icon("icons/shield.svg", 13.0, p.warn))
                                    .child(w.clone())
                            })),
                    )
                })
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(secondary_btn(
                            "imp-rescan",
                            "Rescan",
                            p,
                            cx.listener(|this, _, _, cx| this.open_importer_modal(cx)),
                        ))
                        .when(count > 0, |this| {
                            this.child(primary_btn(
                                "imp-save",
                                Some("icons/check.svg"),
                                "Save Profiles",
                                p,
                                cx.listener(|this, _, _, cx| this.apply_discovered_imports(cx)),
                            ))
                        }),
                ),
        )
}
