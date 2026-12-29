use crate::app::FeryApp;
use crate::icons::icon;
use crate::importer_view::render_importer;
use crate::preview_view::render_preview;
use crate::profile_modal::render_new_profile;
use crate::ssh_view::render_ssh_cmd;
use crate::state::{ActiveModal, PaletteAction, palette_items};
use crate::sync_view::render_sync_diff;
use crate::theme::{Palette, mono_font};
use crate::ui::{kbd_pill, primary_btn, secondary_btn, toggle_switch};
use gpui::{Context, FontWeight, div, prelude::*, px};

pub fn render_modal(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    let body = match &app.modal {
        ActiveModal::None => return div().into_any_element(),
        ActiveModal::Importer(res) => render_importer(res, p, cx).into_any_element(),
        ActiveModal::Settings => render_settings(app, p, cx).into_any_element(),
        ActiveModal::Palette => render_palette(app, p, cx).into_any_element(),
        ActiveModal::Preview(data) => render_preview(data, p, cx).into_any_element(),
        ActiveModal::NewProfile(draft) => render_new_profile(draft, p, cx).into_any_element(),
        ActiveModal::SyncDiff(st) => render_sync_diff(st, p, cx).into_any_element(),
        ActiveModal::SshCmd(st) => render_ssh_cmd(st, p, cx).into_any_element(),
        ActiveModal::NewFolder { pane, draft } => {
            render_new_folder(*pane, draft.clone(), p, cx).into_any_element()
        }
        ActiveModal::ConfirmDelete { pane, targets } => {
            render_confirm_delete(*pane, targets.clone(), p, cx).into_any_element()
        }
    };

    div()
        .id("modal-backdrop")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(p.modal_backdrop)
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_modal(cx);
        }))
        .child(
            div()
                .id("modal-card")
                .w(px(580.0))
                .max_h(px(560.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border_strong)
                .rounded(px(12.0))
                .shadow_lg()
                .overflow_hidden()
                .on_click(|_, _, _| {})
                .child(body),
        )
        .into_any_element()
}

fn render_settings(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    let s = &app.settings;
    div()
        .flex()
        .flex_col()
        .child(modal_header("icons/settings.svg", "Settings", p, cx))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(setting_row(
                    "Dark mode",
                    "Use carbon-zinc studio palette",
                    "set-theme",
                    matches!(s.theme, crate::theme::ThemeMode::Dark),
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_theme(cx)),
                ))
                .child(setting_row(
                    "Verify transfers with BLAKE3",
                    "Re-hash destination bytes after every upload",
                    "set-verify",
                    s.verify_blake3,
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_verify(cx)),
                ))
                .child(setting_row(
                    "Confirm before deleting",
                    "Show confirmation dialog before removing files",
                    "set-confirm-del",
                    s.confirm_delete,
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_confirm_delete(cx)),
                ))
                .child(setting_row(
                    "Show hidden files",
                    "Display dotfiles starting with a period",
                    "set-hidden",
                    s.show_hidden,
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_show_hidden(cx)),
                ))
                .child(
                    div()
                        .px_3()
                        .py_2p5()
                        .rounded_lg()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child("Parallel transfer slots"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child("Semaphore-bounded concurrency (1–64)"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(secondary_btn(
                                    "conc-dec",
                                    "−",
                                    p,
                                    cx.listener(|this, _, _, cx| this.adjust_concurrency(-2, cx)),
                                ))
                                .child(
                                    div()
                                        .w(px(36.0))
                                        .flex()
                                        .justify_center()
                                        .font_family(mono_font())
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(s.concurrency.to_string()),
                                )
                                .child(secondary_btn(
                                    "conc-inc",
                                    "+",
                                    p,
                                    cx.listener(|this, _, _, cx| this.adjust_concurrency(2, cx)),
                                )),
                        ),
                ),
        )
}

fn render_palette(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    let selected = app.palette_selected;
    div()
        .flex()
        .flex_col()
        .child(modal_header("icons/command.svg", "Command Palette", p, cx))
        .child(
            div().p_2().flex().flex_col().gap_0p5().children(
                palette_items()
                    .iter()
                    .enumerate()
                    .map(|(ix, (label, key, action))| {
                        let act = *action;
                        let is_sel = ix == selected;
                        let ic = match act {
                            PaletteAction::CopySelection => "icons/arrow-right.svg",
                            PaletteAction::RefreshActive => "icons/refresh.svg",
                            PaletteAction::PreviewSelected => "icons/eye.svg",
                            PaletteAction::EditSelected => "icons/edit.svg",
                            PaletteAction::SyncDiff => "icons/sync.svg",
                            PaletteAction::SshCommand => "icons/terminal.svg",
                            PaletteAction::NewProfile => "icons/plus.svg",
                            PaletteAction::ToggleTheme => "icons/sun.svg",
                            PaletteAction::OpenImporter => "icons/download.svg",
                            PaletteAction::OpenSettings => "icons/settings.svg",
                            PaletteAction::NewFolder => "icons/folder-plus.svg",
                            PaletteAction::ToggleQueue => "icons/layers.svg",
                            PaletteAction::JumpPath => "icons/folder.svg",
                            PaletteAction::RenameSelected => "icons/edit.svg",
                        };
                        div()
                            .id(("pal-item", ix))
                            .h(px(36.0))
                            .px_3()
                            .rounded_lg()
                            .bg(if is_sel {
                                p.accent_soft
                            } else {
                                gpui::transparent_black()
                            })
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .hover(move |s| {
                                s.bg(if is_sel {
                                    p.accent_soft
                                } else {
                                    p.surface_hover
                                })
                            })
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.run_palette_action(act, cx)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(icon(
                                        ic,
                                        14.0,
                                        if is_sel { p.accent_text } else { p.text_muted },
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if is_sel {
                                                FontWeight::MEDIUM
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(p.text)
                                            .child(*label),
                                    ),
                            )
                            .child(kbd_pill(key, p))
                    }),
            ),
        )
}

fn render_new_folder(
    pane: usize,
    draft: String,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let draft_for_create = draft.clone();
    div()
        .flex()
        .flex_col()
        .child(modal_header("icons/folder-plus.svg", "New Folder", p, cx))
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
                        .child("Enter a folder name and press Enter."),
                )
                .child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_lg()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.accent)
                        .font_family(mono_font())
                        .text_xs()
                        .text_color(if draft.is_empty() {
                            p.text_muted
                        } else {
                            p.text
                        })
                        .child(if draft.is_empty() {
                            "new-folder".into()
                        } else {
                            draft
                        }),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(secondary_btn(
                            "mkdir-cancel",
                            "Cancel",
                            p,
                            cx.listener(|this, _, _, cx| this.close_modal(cx)),
                        ))
                        .child(primary_btn(
                            "mkdir-ok",
                            Some("icons/folder-plus.svg"),
                            "Create Folder",
                            p,
                            cx.listener(move |this, _, _, cx| {
                                this.confirm_new_folder(pane, draft_for_create.clone(), cx);
                            }),
                        )),
                ),
        )
}

fn render_confirm_delete(
    pane: usize,
    targets: Vec<crate::selection::DeleteTarget>,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let summary = crate::selection::summarize_delete(&targets);
    let btn_label = if targets.len() == 1 {
        "Delete".to_string()
    } else {
        format!("Delete {} Items", targets.len())
    };
    div()
        .flex()
        .flex_col()
        .child(modal_header("icons/trash.svg", "Confirm Delete", p, cx))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().text_xs().text_color(p.text).child(summary.headline))
                .when(targets.len() > 1, |this| {
                    this.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(summary.preview_names.into_iter().map(|n| {
                                div()
                                    .font_family(mono_font())
                                    .text_size(px(11.0))
                                    .text_color(p.text_secondary)
                                    .child(n)
                            }))
                            .when(summary.overflow_count > 0, |this| {
                                this.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(format!("...and {} more", summary.overflow_count)),
                                )
                            }),
                    )
                })
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(secondary_btn(
                            "del-cancel",
                            "Cancel",
                            p,
                            cx.listener(|this, _, _, cx| this.close_modal(cx)),
                        ))
                        .child(
                            div()
                                .id("del-confirm")
                                .h(px(30.0))
                                .px_3()
                                .rounded_md()
                                .bg(p.danger)
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(gpui::white())
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.execute_delete_batch(pane, targets.clone(), cx);
                                }))
                                .child(icon("icons/trash.svg", 13.0, gpui::white()))
                                .child(btn_label),
                        ),
                ),
        )
}

pub fn modal_header(
    icon_path: &'static str,
    title: impl Into<String>,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    div()
        .h(px(46.0))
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
                .child(icon(icon_path, 15.0, p.accent_text))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(title.into()),
                ),
        )
        .child(
            div()
                .id("modal-close")
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                .child(kbd_pill("ESC", p)),
        )
}

fn setting_row(
    title: &'static str,
    desc: &'static str,
    id: &'static str,
    checked: bool,
    p: Palette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .px_3()
        .py_2p5()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(desc),
                ),
        )
        .child(toggle_switch(id, checked, p, on_click))
}
