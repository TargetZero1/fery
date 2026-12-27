use crate::app::FeryApp;
use crate::state::{DragEntry, SortKey, format_epoch_utc, format_size};
use crate::theme::Palette;
use gpui::{Context, div, prelude::*, px, uniform_list};

const ROW_HEIGHT: f32 = 25.0;

pub fn render_pane(
    app: &FeryApp,
    pane_idx: usize,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let pane = &app.panes[pane_idx];
    let is_active = app.active_pane == pane_idx;
    let border = if is_active { p.border_active } else { p.border };
    let list_id = if pane_idx == 0 {
        "pane-list-left"
    } else {
        "pane-list-right"
    };
    let drop_id = if pane_idx == 0 {
        "pane-drop-left"
    } else {
        "pane-drop-right"
    };

    let row_count = pane.visible.len();
    let badge = pane.source.protocol_badge();
    let source_label = pane.source.display_label();
    let current_path = pane.display_path();
    let status_text = if pane.loading {
        "Loading...".to_string()
    } else {
        format!("{row_count} items")
    };
    let error_msg = pane.error.clone();
    let sort_key = pane.sort_key;
    let sort_arrow = match pane.sort_order {
        crate::state::SortOrder::Asc => "▲",
        crate::state::SortOrder::Desc => "▼",
    };

    let arrow_for = |k: SortKey| {
        if sort_key == k { sort_arrow } else { "" }
    };

    div()
        .id(drop_id)
        .flex_1()
        .h_full()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(p.surface)
        .border_1()
        .border_color(border)
        .rounded_md()
        .overflow_hidden()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                if this.active_pane != pane_idx {
                    this.active_pane = pane_idx;
                    cx.notify();
                }
            }),
        )
        .on_drop(cx.listener(move |this, drag: &DragEntry, _, cx| {
            if drag.source_pane != pane_idx {
                this.enqueue_copy(
                    drag.source_pane,
                    pane_idx,
                    drag.path.clone(),
                    drag.name.to_string(),
                    cx,
                );
            }
        }))
        .child(
            div()
                .h(px(34.0))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .bg(p.header_bg)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(if is_active { p.accent_bg } else { p.surface })
                        .text_xs()
                        .text_color(if is_active {
                            gpui::white()
                        } else {
                            p.text_muted
                        })
                        .child(badge),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(p.text)
                        .child(source_label),
                )
                .child(div().text_xs().text_color(p.text_muted).child(status_text)),
        )
        .child(
            div()
                .h(px(30.0))
                .px_2()
                .flex()
                .items_center()
                .gap_1p5()
                .bg(p.surface_alt)
                .border_b_1()
                .border_color(p.border)
                .child(action_btn(
                    ("up", pane_idx),
                    "Up",
                    p,
                    cx.listener(move |this, _, _, cx| this.go_up(pane_idx, cx)),
                ))
                .child(action_btn(
                    ("ref", pane_idx),
                    "Refresh",
                    p,
                    cx.listener(move |this, _, _, cx| this.refresh_pane(pane_idx, cx)),
                ))
                .child(action_btn(
                    ("mkdir", pane_idx),
                    "+Folder",
                    p,
                    cx.listener(move |this, _, _, cx| this.open_new_folder_modal(pane_idx, cx)),
                ))
                .child(action_btn(
                    ("cp", pane_idx),
                    if pane_idx == 0 {
                        "Copy →"
                    } else {
                        "← Copy"
                    },
                    p,
                    cx.listener(move |this, _, _, cx| {
                        this.copy_selected_between(pane_idx, 1 - pane_idx, cx)
                    }),
                ))
                .child(action_btn(
                    ("prev", pane_idx),
                    "Preview",
                    p,
                    cx.listener(move |this, _, _, cx| this.preview_selected(pane_idx, cx)),
                ))
                .child(action_btn(
                    ("edit", pane_idx),
                    "Edit",
                    p,
                    cx.listener(move |this, _, _, cx| this.edit_selected_on_save(pane_idx, cx)),
                ))
                .child(action_btn(
                    ("del", pane_idx),
                    "Del",
                    p,
                    cx.listener(move |this, _, _, cx| this.request_delete_selected(pane_idx, cx)),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(current_path),
                ),
        )
        .when(app.filter_active || !app.filter_query.is_empty(), |this| {
            let ftext = if app.filter_query.is_empty() {
                "Type to filter active pane (Esc to clear)...".to_string()
            } else {
                format!("Filter: {}", app.filter_query)
            };
            this.child(
                div()
                    .px_3()
                    .py_1()
                    .bg(p.surface_alt)
                    .border_b_1()
                    .border_color(if app.filter_active && is_active {
                        p.border_active
                    } else {
                        p.border
                    })
                    .text_xs()
                    .text_color(if app.filter_query.is_empty() {
                        p.text_dim
                    } else {
                        p.text
                    })
                    .child(ftext),
            )
        })
        .when_some(error_msg, |this, msg| {
            this.child(
                div()
                    .px_3()
                    .py_1()
                    .bg(p.surface_alt)
                    .border_b_1()
                    .border_color(p.danger)
                    .text_xs()
                    .text_color(p.danger)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(msg),
            )
        })
        .child(
            div()
                .w_full()
                .h(px(24.0))
                .px_3()
                .flex()
                .items_center()
                .gap_2()
                .bg(p.surface_alt)
                .border_b_1()
                .border_color(p.border)
                .text_xs()
                .text_color(p.text_muted)
                .child(
                    div()
                        .id(("sort-name", pane_idx))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.sort_pane(pane_idx, SortKey::Name, cx);
                        }))
                        .child(format!("Name {}", arrow_for(SortKey::Name))),
                )
                .child(
                    div()
                        .id(("sort-size", pane_idx))
                        .flex_none()
                        .w(px(88.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.sort_pane(pane_idx, SortKey::Size, cx);
                        }))
                        .child(format!("Size {}", arrow_for(SortKey::Size))),
                )
                .child(
                    div()
                        .id(("sort-mod", pane_idx))
                        .flex_none()
                        .w(px(124.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.sort_pane(pane_idx, SortKey::Modified, cx);
                        }))
                        .child(format!("Modified {}", arrow_for(SortKey::Modified))),
                ),
        )
        .child(
            div().flex_1().min_h_0().w_full().child(
                uniform_list(
                    list_id,
                    row_count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                        let pane = &this.panes[pane_idx];
                        let selected = pane.selected;
                        range
                            .map(|vis_ix| {
                                let entry = &pane.entries[pane.visible[vis_ix]];
                                let is_sel = selected == Some(vis_ix);
                                let row_bg = if is_sel {
                                    p.row_sel
                                } else if vis_ix % 2 == 0 {
                                    p.surface
                                } else {
                                    p.row_alt
                                };
                                let name_color = if entry.is_dir() { p.dir_text } else { p.text };
                                let prefix = if entry.is_dir() { "[D] " } else { "" };
                                let mod_text = entry
                                    .modified_epoch_secs
                                    .map(format_epoch_utc)
                                    .unwrap_or_else(|| "—".to_string());
                                let drag = DragEntry::new(
                                    pane_idx,
                                    entry.name.clone(),
                                    entry.path.clone(),
                                );
                                let is_dir = entry.is_dir();
                                let entry_path = entry.path.clone();

                                div()
                                    .id((list_id, vis_ix))
                                    .w_full()
                                    .h(px(ROW_HEIGHT))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .bg(row_bg)
                                    .text_xs()
                                    .cursor_pointer()
                                    .on_drag(drag, |info: &DragEntry, pos, _, cx| {
                                        cx.new(|_| info.clone().at_position(pos))
                                    })
                                    .on_click(cx.listener(
                                        move |this, ev: &gpui::ClickEvent, _, cx| {
                                            this.active_pane = pane_idx;
                                            this.panes[pane_idx].selected = Some(vis_ix);
                                            if ev.click_count() >= 2 && is_dir {
                                                this.navigate_pane(
                                                    pane_idx,
                                                    entry_path.clone(),
                                                    cx,
                                                );
                                            } else {
                                                cx.notify();
                                            }
                                        },
                                    ))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_color(name_color)
                                            .child(format!("{prefix}{}", entry.name)),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(88.0))
                                            .text_color(p.text_muted)
                                            .child(format_size(entry.size, is_dir)),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(124.0))
                                            .text_color(p.text_dim)
                                            .child(mod_text),
                                    )
                            })
                            .collect()
                    }),
                )
                .h_full()
                .w_full()
                .track_scroll(&pane.scroll),
            ),
        )
}

fn action_btn(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    p: Palette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.border_color(p.accent))
        .on_click(on_click)
        .child(label)
}
