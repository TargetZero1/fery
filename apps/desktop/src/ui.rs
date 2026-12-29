use crate::icons::icon;
use crate::theme::{Palette, mono_font};
use gpui::{ClickEvent, ElementId, FontWeight, Hsla, Window, div, prelude::*, px};

pub fn ghost_btn(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    label: impl Into<String>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .h(px(28.0))
        .px_2()
        .rounded_md()
        .flex()
        .items_center()
        .gap_1p5()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_secondary)
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_hover).text_color(p.text))
        .on_click(on_click)
        .child(icon(icon_path, 14.0, p.text_secondary))
        .child(label.into())
}

pub fn danger_ghost_btn(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    label: &'static str,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .h(px(28.0))
        .px_2()
        .rounded_md()
        .flex()
        .items_center()
        .gap_1p5()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_secondary)
        .cursor_pointer()
        .hover(move |s| s.bg(p.danger_soft).text_color(p.danger))
        .on_click(on_click)
        .child(icon(icon_path, 14.0, p.text_secondary))
        .child(label)
}

pub fn icon_btn(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    color: Hsla,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .size(px(28.0))
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_hover))
        .on_click(on_click)
        .child(icon(icon_path, 15.0, color))
}

pub fn primary_btn(
    id: impl Into<ElementId>,
    icon_path: Option<&'static str>,
    label: &'static str,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .h(px(30.0))
        .px_3()
        .rounded_md()
        .bg(p.accent)
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(gpui::white())
        .cursor_pointer()
        .hover(move |s| s.bg(p.accent_hover))
        .on_click(on_click)
        .when_some(icon_path, |this, path| {
            this.child(icon(path, 14.0, gpui::white()))
        })
        .child(label)
}

pub fn secondary_btn(
    id: impl Into<ElementId>,
    label: &'static str,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .h(px(30.0))
        .px_3()
        .rounded_md()
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_hover))
        .on_click(on_click)
        .child(label)
}

pub fn kbd_pill(text: &'static str, p: Palette) -> impl IntoElement {
    div()
        .flex_none()
        .px_1p5()
        .py(px(2.0))
        .rounded_sm()
        .bg(p.surface_hover)
        .border_1()
        .border_color(p.border)
        .font_family(mono_font())
        .text_size(px(10.0))
        .text_color(p.text_muted)
        .child(text)
}

pub fn proto_badge(proto: &'static str, p: Palette) -> impl IntoElement {
    let (fg, bg) = p.protocol_color(proto);
    div()
        .flex_none()
        .px_1p5()
        .py(px(2.0))
        .rounded_sm()
        .bg(bg)
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(proto)
}

pub fn toggle_switch(
    id: impl Into<ElementId>,
    checked: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .w(px(36.0))
        .h(px(20.0))
        .p(px(2.0))
        .rounded_full()
        .bg(if checked { p.accent } else { p.border_strong })
        .flex()
        .items_center()
        .when(checked, |this| this.justify_end())
        .when(!checked, |this| this.justify_start())
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .size(px(16.0))
                .rounded_full()
                .bg(gpui::white())
                .shadow_sm(),
        )
}

pub fn selection_pill(
    id: impl Into<ElementId>,
    count: usize,
    total_bytes: u64,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let text = if total_bytes > 0 {
        format!(
            "{count} selected · {}",
            crate::state::format_size(total_bytes, false)
        )
    } else {
        format!("{count} selected")
    };
    div()
        .id(id)
        .flex_none()
        .px_2()
        .py(px(2.0))
        .rounded_full()
        .bg(p.accent_soft)
        .border_1()
        .border_color(p.accent)
        .font_family(mono_font())
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.accent_text)
        .cursor_pointer()
        .on_click(on_click)
        .child(text)
}
