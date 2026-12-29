//! Settings modal UI and `FeryApp` settings mutation handlers.

use crate::app::FeryApp;
use crate::modals_view::modal_header;
use crate::settings::BANDWIDTH_PRESETS_KBPS;
use crate::theme::{Palette, mono_font};
use crate::ui::{secondary_btn, toggle_switch};
use gpui::{Context, FontWeight, div, prelude::*, px};

impl FeryApp {
    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.settings.theme = self.settings.theme.toggle();
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn toggle_verify(&mut self, cx: &mut Context<Self>) {
        self.settings.verify_blake3 = !self.settings.verify_blake3;
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn toggle_confirm_delete(&mut self, cx: &mut Context<Self>) {
        self.settings.confirm_delete = !self.settings.confirm_delete;
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn toggle_show_hidden(&mut self, cx: &mut Context<Self>) {
        self.settings.show_hidden = !self.settings.show_hidden;
        let _ = self.settings.save_default();
        self.recompute_active_filter(cx);
    }

    pub fn adjust_concurrency(&mut self, delta: isize, cx: &mut Context<Self>) {
        let next = (self.settings.concurrency as isize + delta).clamp(1, 64) as usize;
        self.settings.concurrency = next;
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn set_bandwidth_limit_kbps(&mut self, kbps: Option<u64>, cx: &mut Context<Self>) {
        self.settings.bandwidth_limit_kbps = kbps;
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn toggle_checkpoints(&mut self, cx: &mut Context<Self>) {
        self.settings.use_checkpoints = !self.settings.use_checkpoints;
        let _ = self.settings.save_default();
        cx.notify();
    }
}

pub fn render_settings(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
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
                .gap_2()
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
                    "Resumable checkpoints",
                    "Save atomic progress so interrupted transfers skip finished files",
                    "set-checkpoints",
                    s.use_checkpoints,
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_checkpoints(cx)),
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
                        .py_2()
                        .rounded_lg()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child("Bandwidth limit"),
                                )
                                .child(
                                    div()
                                        .font_family(mono_font())
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child("Aggregate cap across all active slots"),
                                ),
                        )
                        .child(
                            div().flex().items_center().gap_1p5().children(
                                BANDWIDTH_PRESETS_KBPS.iter().enumerate().map(
                                    |(ix, (label, val))| {
                                        let active = s.bandwidth_limit_kbps == *val;
                                        let target = *val;
                                        div()
                                            .id(("bw-preset", ix))
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .border_1()
                                            .border_color(if active { p.accent } else { p.border })
                                            .bg(if active {
                                                p.accent_soft
                                            } else {
                                                p.surface_elevated
                                            })
                                            .text_size(px(11.0))
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if active {
                                                p.accent_text
                                            } else {
                                                p.text_secondary
                                            })
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_bandwidth_limit_kbps(target, cx);
                                            }))
                                            .child(*label)
                                    },
                                ),
                            ),
                        ),
                )
                .child(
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
        .py_2()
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
