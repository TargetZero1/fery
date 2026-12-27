use crate::app::FeryApp;
use crate::preview::{PreviewData, PreviewKind};
use crate::state::format_size;
use crate::theme::Palette;
use gpui::{Context, div, prelude::*, px};

pub fn render_preview(
    data: &PreviewData,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let kind_label = match data.kind {
        PreviewKind::Text => "TEXT",
        PreviewKind::Binary => "BINARY (HEX HEADER)",
    };
    let size_label = format_size(data.total_bytes as u64, false);
    let trunc_label = if data.truncated { " · truncated" } else { "" };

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
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(p.text).child(data.name.clone()))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!("{kind_label} · {size_label}{trunc_label}")),
                        ),
                )
                .child(
                    div()
                        .id("preview-close")
                        .px_1()
                        .text_xs()
                        .text_color(p.text_muted)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                        .child("Esc"),
                ),
        )
        .child(
            div()
                .id("preview-scroll")
                .p_3()
                .max_h(px(440.0))
                .overflow_y_scroll()
                .bg(p.surface_alt)
                .text_xs()
                .text_color(p.text)
                .child(data.body.clone()),
        )
}
