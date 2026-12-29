use crate::app::FeryApp;
use crate::icons::{file_icon_for, icon};
use crate::state::{DragEntry, format_epoch_utc, format_size};
use crate::theme::{Palette, mono_font};
use gpui::{Context, FontWeight, div, prelude::*, px};

pub(crate) const ROW_HEIGHT: f32 = 32.0;

pub(crate) fn render_pane_row(
    app: &FeryApp,
    pane_idx: usize,
    list_id: &'static str,
    vis_ix: usize,
    vis_len: usize,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement + use<> {
    let pane = &app.panes[pane_idx];
    let entry = &pane.entries[pane.visible[vis_ix]];
    let is_sel = pane.selection.is_selected(vis_ix);
    let is_dir = entry.is_dir();
    let (ic_path, ic_color) = file_icon_for(&entry.name, is_dir, &p);
    let mod_text = entry
        .modified_epoch_secs
        .map(format_epoch_utc)
        .unwrap_or_else(|| "—".to_string());
    let drag = if is_sel && pane.selection.len() > 1 {
        let batch = pane
            .selected_entries()
            .into_iter()
            .map(|e| (e.path.clone(), e.name.clone()))
            .collect();
        DragEntry::batch(pane_idx, batch)
    } else {
        DragEntry::single(pane_idx, entry.name.clone(), entry.path.clone())
    };
    let entry_path = entry.path.clone();
    let rename_draft = pane
        .rename
        .as_ref()
        .filter(|r| r.vis_ix == vis_ix && r.old_path == entry.path)
        .map(|r| r.draft.clone());
    let is_renaming = rename_draft.is_some();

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
        .hover(move |s| s.bg(if is_sel { p.row_sel } else { p.row_hover }))
        .on_drag(drag, |info: &DragEntry, pos, _, cx| {
            cx.new(|_| info.clone().at_position(pos))
        })
        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
            if is_renaming {
                return;
            }
            let mods = ev.modifiers();
            let ctrl = mods.control || mods.platform;
            let shift = mods.shift;
            this.active_pane = pane_idx;
            if ev.click_count() >= 2 && is_dir && !ctrl && !shift {
                this.panes[pane_idx]
                    .selection
                    .click(vis_ix, false, false, vis_len);
                this.navigate_pane(pane_idx, entry_path.clone(), cx);
            } else {
                this.panes[pane_idx]
                    .selection
                    .click(vis_ix, ctrl, shift, vis_len);
                cx.notify();
            }
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .child(icon(ic_path, 15.0, ic_color))
                .child(if let Some(draft) = rename_draft {
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(22.0))
                        .px_2()
                        .rounded_sm()
                        .bg(p.canvas)
                        .border_1()
                        .border_color(p.accent)
                        .flex()
                        .items_center()
                        .font_family(mono_font())
                        .text_size(px(12.0))
                        .text_color(p.text)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(draft)
                        .into_any_element()
                } else {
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
                        .child(entry.name.clone())
                        .into_any_element()
                }),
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
}
