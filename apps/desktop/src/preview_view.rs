use crate::app::FeryApp;
use crate::modals_view::modal_header;
use crate::preview::{PreviewData, PreviewKind};
use crate::state::format_size;
use crate::theme::{Palette, mono_font};
use gpui::{Context, div, prelude::*, px};

pub fn render_preview(
    data: &PreviewData,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let kind_label = match data.kind {
        PreviewKind::Text => "TEXT",
        PreviewKind::Binary => "HEX HEADER",
    };
    let size_label = format_size(data.total_bytes as u64, false);
    let trunc_label = if data.truncated { " · truncated" } else { "" };

    div()
        .flex()
        .flex_col()
        .child(modal_header(
            "icons/eye.svg",
            format!(
                "{}  ·  {kind_label}  ·  {size_label}{trunc_label}",
                data.name
            ),
            p,
            cx,
        ))
        .child(
            div()
                .id("preview-scroll")
                .p_4()
                .max_h(px(460.0))
                .overflow_y_scroll()
                .bg(p.canvas)
                .font_family(mono_font())
                .text_size(px(11.5))
                .text_color(p.text)
                .child(data.body.clone()),
        )
}
