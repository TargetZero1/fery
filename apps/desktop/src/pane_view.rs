use crate::app::FeryApp;
use crate::icons::{file_icon_for, icon};
use crate::state::{DragEntry, SortKey, SortOrder, format_epoch_utc, format_size};
use crate::theme::{Palette, mono_font};
use crate::ui::{danger_ghost_btn, ghost_btn, icon_btn, kbd_pill, proto_badge};
use gpui::{Context, FontWeight, MouseButton, div, prelude::*, px, uniform_list};

const ROW_HEIGHT: f32 = 32.0;

pub fn render_pane(
    app: &FeryApp,
    pane_idx: usize,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let pane = &app.panes[pane_idx];
    let is_active = app.active_pane == pane_idx;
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
    let count_text = if pane.loading {
        "Loading...".to_string()
    } else {
        format!("{row_count} items")
    };
    let error_msg = pane.error.clone();
    let sort_key = pane.sort_key;
    let sort_arrow = match pane.sort_order {
        SortOrder::Asc => "↑",
        SortOrder::Desc => "↓",
    };
    let arrow_for = |k: SortKey| if sort_key == k { sort_arrow } else { "" };
    let filter_text = if app.filter_query.is_empty() {
        "Filter...".to_string()
    } else {
        app.filter_query.clone()
    };

    div()
        .id(drop_id)
        .flex_1()
        .h_full()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(p.surface)
        .when(pane_idx == 0, |this| {
            this.border_r_1().border_color(p.border)
        })
        .border_t_2()
        .border_color(if is_active {
            p.accent
        } else {
            gpui::transparent_black()
        })
        .on_mouse_down(
            MouseButton::Left,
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
                .h(px(42.0))
                .px_3()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .bg(p.header_bg)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(proto_badge(badge, p))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(source_label),
                        )
                        .child(
                            div()
                                .font_family(mono_font())
                                .text_size(px(11.5))
                                .text_color(p.text_muted)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(current_path),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .px_2()
                        .py(px(2.0))
                        .rounded_full()
                        .bg(p.surface_hover)
                        .font_family(mono_font())
                        .text_size(px(10.5))
                        .text_color(p.text_muted)
                        .child(count_text),
                ),
        )
        .child(
            div()
                .h(px(36.0))
                .px_2()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .bg(p.surface)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .min_w_0()
                        .child(icon_btn(
                            ("up", pane_idx),
                            "icons/arrow-up.svg",
                            p.text_secondary,
                            p,
                            cx.listener(move |this, _, _, cx| this.go_up(pane_idx, cx)),
                        ))
                        .child(icon_btn(
                            ("ref", pane_idx),
                            "icons/refresh.svg",
                            p.text_secondary,
                            p,
                            cx.listener(move |this, _, _, cx| this.refresh_pane(pane_idx, cx)),
                        ))
                        .child(icon_btn(
                            ("mkdir", pane_idx),
                            "icons/folder-plus.svg",
                            p.text_secondary,
                            p,
                            cx.listener(move |this, _, _, cx| {
                                this.open_new_folder_modal(pane_idx, cx)
                            }),
                        ))
                        .child(
                            div()
                                .id(("filter-pill", pane_idx))
                                .ml_1()
                                .h(px(26.0))
                                .w(px(120.0))
                                .px_2()
                                .rounded_md()
                                .bg(p.surface_hover)
                                .border_1()
                                .border_color(if app.filter_active && is_active {
                                    p.accent
                                } else {
                                    gpui::transparent_black()
                                })
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.active_pane = pane_idx;
                                    this.filter_active = true;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .min_w_0()
                                        .child(icon("icons/search.svg", 12.0, p.text_muted))
                                        .child(
                                            div()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_size(px(11.5))
                                                .text_color(if app.filter_query.is_empty() {
                                                    p.text_muted
                                                } else {
                                                    p.text
                                                })
                                                .child(filter_text),
                                        ),
                                )
                                .when(app.filter_query.is_empty(), |this| {
                                    this.child(kbd_pill("/", p))
                                }),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .child(ghost_btn(
                            ("cp", pane_idx),
                            if pane_idx == 0 {
                                "icons/arrow-right.svg"
                            } else {
                                "icons/arrow-left.svg"
                            },
                            "Copy",
                            p,
                            cx.listener(move |this, _, _, cx| {
                                this.copy_selected_between(pane_idx, 1 - pane_idx, cx)
                            }),
                        ))
                        .child(ghost_btn(
                            ("prev", pane_idx),
                            "icons/eye.svg",
                            "Preview",
                            p,
                            cx.listener(move |this, _, _, cx| this.preview_selected(pane_idx, cx)),
                        ))
                        .child(ghost_btn(
                            ("edit", pane_idx),
                            "icons/edit.svg",
                            "Edit",
                            p,
                            cx.listener(move |this, _, _, cx| {
                                this.edit_selected_on_save(pane_idx, cx)
                            }),
                        ))
                        .child(danger_ghost_btn(
                            ("del", pane_idx),
                            "icons/trash.svg",
                            "",
                            p,
                            cx.listener(move |this, _, _, cx| {
                                this.request_delete_selected(pane_idx, cx)
                            }),
                        )),
                ),
        )
        .when_some(error_msg, |this, msg| {
            this.child(
                div()
                    .px_3()
                    .py_1p5()
                    .bg(p.danger_soft)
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
                .h(px(28.0))
                .px_3()
                .flex_none()
                .flex()
                .items_center()
                .gap_3()
                .bg(p.surface)
                .border_b_1()
                .border_color(p.border)
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text_muted)
                .child(
                    div()
                        .id(("sort-name", pane_idx))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .hover(move |s| s.text_color(p.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.sort_pane(pane_idx, SortKey::Name, cx);
                        }))
                        .child(format!("Name {}", arrow_for(SortKey::Name))),
                )
                .child(
                    div()
                        .id(("sort-size", pane_idx))
                        .flex_none()
                        .w(px(84.0))
                        .text_right()
                        .cursor_pointer()
                        .hover(move |s| s.text_color(p.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.sort_pane(pane_idx, SortKey::Size, cx);
                        }))
                        .child(format!("Size {}", arrow_for(SortKey::Size))),
                )
                .child(
                    div()
                        .id(("sort-mod", pane_idx))
                        .flex_none()
                        .w(px(130.0))
                        .text_right()
                        .cursor_pointer()
                        .hover(move |s| s.text_color(p.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.sort_pane(pane_idx, SortKey::Modified, cx);
                        }))
                        .child(format!("Modified {}", arrow_for(SortKey::Modified))),
                ),
        )
        .when(row_count == 0 && !pane.loading, |this| {
            this.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(icon("icons/folder.svg", 28.0, p.text_muted))
                    .child("This folder is empty"),
            )
        })
        .when(row_count > 0, |this| {
            this.child(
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
                                    let is_dir = entry.is_dir();
                                    let (ic_path, ic_color) =
                                        file_icon_for(&entry.name, is_dir, &p);
                                    let mod_text = entry
                                        .modified_epoch_secs
                                        .map(format_epoch_utc)
                                        .unwrap_or_else(|| "—".to_string());
                                    let drag = DragEntry::new(
                                        pane_idx,
                                        entry.name.clone(),
                                        entry.path.clone(),
                                    );
                                    let entry_path = entry.path.clone();

                                    div()
                                        .id((list_id, vis_ix))
                                        .w_full()
                                        .h(px(ROW_HEIGHT))
                                        .px_3()
                                        .flex()
                                        .items_center()
                                        .gap_3()
                                        .border_l_2()
                                        .border_color(if is_sel {
                                            p.accent
                                        } else {
                                            gpui::transparent_black()
                                        })
                                        .bg(if is_sel {
                                            p.row_sel
                                        } else if vis_ix % 2 == 1 {
                                            p.row_alt
                                        } else {
                                            p.surface
                                        })
                                        .cursor_pointer()
                                        .hover(move |s| {
                                            s.bg(if is_sel { p.row_sel } else { p.row_hover })
                                        })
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
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(icon(ic_path, 15.0, ic_color))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_size(px(12.5))
                                                        .font_weight(if is_dir {
                                                            FontWeight::MEDIUM
                                                        } else {
                                                            FontWeight::NORMAL
                                                        })
                                                        .text_color(p.text)
                                                        .child(entry.name.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_none()
                                                .w(px(84.0))
                                                .text_right()
                                                .font_family(mono_font())
                                                .text_size(px(11.5))
                                                .text_color(p.text_secondary)
                                                .child(format_size(entry.size, is_dir)),
                                        )
                                        .child(
                                            div()
                                                .flex_none()
                                                .w(px(130.0))
                                                .text_right()
                                                .font_family(mono_font())
                                                .text_size(px(11.5))
                                                .text_color(p.text_muted)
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
        })
}
