use crate::app::FeryApp;
use crate::preview_view::render_preview;
use crate::profile_modal::render_new_profile;
use crate::ssh_view::render_ssh_cmd;
use crate::state::{ActiveModal, palette_items};
use crate::sync_view::render_sync_diff;
use crate::theme::Palette;
use gpui::{Context, div, prelude::*, px};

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
        ActiveModal::ConfirmDelete { pane, path, name } => {
            render_confirm_delete(*pane, path.clone(), name.clone(), p, cx).into_any_element()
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
                .w(px(540.0))
                .max_h(px(520.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border_active)
                .rounded_md()
                .shadow_lg()
                .overflow_hidden()
                .on_click(|_, _, _| {})
                .child(body),
        )
        .into_any_element()
}

fn render_importer(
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
        .child(modal_header("Import Profiles (SSH / AWS / FileZilla)", p, cx))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(format!(
                            "Discovered {count} profile(s). Passwords are stripped — only AuthRef handles are saved."
                        )),
                )
                .when(!profiles.is_empty(), |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(profiles.iter().take(8).map(|prof| {
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .bg(p.surface_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .justify_between()
                                    .text_xs()
                                    .child(div().text_color(p.text).child(prof.name.clone()))
                                    .child(
                                        div()
                                            .text_color(p.accent)
                                            .child(prof.protocol.as_str().to_uppercase()),
                                    )
                            })),
                    )
                })
                .when(!warnings.is_empty(), |this| {
                    this.child(
                        div()
                            .p_2()
                            .rounded_sm()
                            .bg(p.surface_alt)
                            .border_1()
                            .border_color(p.warn)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(warnings.iter().take(5).map(|w| {
                                div().text_xs().text_color(p.warn).child(w.clone())
                            })),
                    )
                })
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(modal_btn("imp-rescan", "Rescan", false, p, cx.listener(|this, _, _, cx| {
                            this.open_importer_modal(cx);
                        })))
                        .when(count > 0, |this| {
                            this.child(modal_btn(
                                "imp-save",
                                "Save to profiles.toml",
                                true,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.apply_discovered_imports(cx);
                                }),
                            ))
                        }),
                ),
        )
}

fn render_settings(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    let s = &app.settings;
    div()
        .flex()
        .flex_col()
        .child(modal_header("Settings", p, cx))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(setting_row(
                    "Theme",
                    s.theme.label(),
                    "set-theme",
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_theme(cx)),
                ))
                .child(setting_row(
                    "Verify transfers with BLAKE3",
                    if s.verify_blake3 { "On" } else { "Off" },
                    "set-verify",
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_verify(cx)),
                ))
                .child(setting_row(
                    "Confirm before deleting",
                    if s.confirm_delete { "On" } else { "Off" },
                    "set-confirm-del",
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_confirm_delete(cx)),
                ))
                .child(setting_row(
                    "Show hidden files (dotfiles)",
                    if s.show_hidden { "On" } else { "Off" },
                    "set-hidden",
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_show_hidden(cx)),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_2()
                        .py_1p5()
                        .rounded_sm()
                        .bg(p.surface_alt)
                        .border_1()
                        .border_color(p.border)
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text)
                                .child("Parallel transfer slots (1–64)"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(modal_btn(
                                    "conc-dec",
                                    "-",
                                    false,
                                    p,
                                    cx.listener(|this, _, _, cx| this.adjust_concurrency(-2, cx)),
                                ))
                                .child(
                                    div()
                                        .w(px(32.0))
                                        .text_xs()
                                        .text_color(p.text)
                                        .child(s.concurrency.to_string()),
                                )
                                .child(modal_btn(
                                    "conc-inc",
                                    "+",
                                    false,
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
        .child(modal_header("Command Palette (Up/Down + Enter)", p, cx))
        .child(
            div()
                .p_3()
                .flex()
                .flex_col()
                .gap_1()
                .children(
                    palette_items()
                        .iter()
                        .enumerate()
                        .map(|(ix, (label, key, action))| {
                            let act = *action;
                            let is_sel = ix == selected;
                            div()
                                .id(("pal-item", ix))
                                .px_3()
                                .py_2()
                                .rounded_sm()
                                .bg(if is_sel { p.row_sel } else { p.surface_alt })
                                .border_1()
                                .border_color(if is_sel { p.border_active } else { p.border })
                                .flex()
                                .justify_between()
                                .cursor_pointer()
                                .hover(move |s| s.border_color(p.accent))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_palette_action(act, cx);
                                }))
                                .child(div().text_xs().text_color(p.text).child(*label))
                                .child(div().text_xs().text_color(p.text_muted).child(*key))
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
        .child(modal_header("New Folder", p, cx))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Type folder name and press Enter (Backspace to edit):"),
                )
                .child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_sm()
                        .bg(p.surface_alt)
                        .border_1()
                        .border_color(p.border_active)
                        .text_xs()
                        .text_color(p.text)
                        .child(if draft.is_empty() {
                            "new-folder".to_string()
                        } else {
                            draft
                        }),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(modal_btn(
                            "mkdir-cancel",
                            "Cancel",
                            false,
                            p,
                            cx.listener(|this, _, _, cx| this.close_modal(cx)),
                        ))
                        .child(modal_btn(
                            "mkdir-ok",
                            "Create",
                            true,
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
    path: String,
    name: String,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .child(modal_header("Confirm Delete", p, cx))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text)
                        .child(format!("Permanently remove '{name}'?")),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(modal_btn(
                            "del-cancel",
                            "Cancel",
                            false,
                            p,
                            cx.listener(|this, _, _, cx| this.close_modal(cx)),
                        ))
                        .child(modal_btn(
                            "del-confirm",
                            "Delete",
                            true,
                            p,
                            cx.listener(move |this, _, _, cx| {
                                this.execute_delete(pane, path.clone(), cx);
                            }),
                        )),
                ),
        )
}

fn modal_header(title: &'static str, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    div()
        .h(px(36.0))
        .px_4()
        .flex()
        .items_center()
        .justify_between()
        .bg(p.header_bg)
        .border_b_1()
        .border_color(p.border)
        .child(div().text_xs().text_color(p.text).child(title))
        .child(
            div()
                .id("modal-close")
                .px_1()
                .text_xs()
                .text_color(p.text_muted)
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                .child("Esc"),
        )
}

fn setting_row(
    label: &'static str,
    value: &'static str,
    id: &'static str,
    p: Palette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .px_2()
        .py_1p5()
        .rounded_sm()
        .bg(p.surface_alt)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_xs().text_color(p.text).child(label))
        .child(modal_btn(id, value, false, p, on_click))
}

fn modal_btn(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    primary: bool,
    p: Palette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_sm()
        .bg(if primary { p.accent_bg } else { p.surface })
        .border_1()
        .border_color(if primary { p.accent } else { p.border })
        .text_xs()
        .text_color(if primary { gpui::white() } else { p.text })
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}
