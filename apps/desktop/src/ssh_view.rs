use crate::app::FeryApp;
use crate::theme::Palette;
use gpui::{Context, div, prelude::*, px};

#[derive(Debug, Clone)]
pub struct SshCmdState {
    pub pane: usize,
    pub host_label: String,
    pub draft: String,
    pub running: bool,
    pub log: Vec<String>,
}

pub fn render_ssh_cmd(
    state: &SshCmdState,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let prompt_text = if state.draft.is_empty() {
        "Type a command (e.g. ls -la) and press Enter".to_string()
    } else {
        state.draft.clone()
    };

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
                        .text_xs()
                        .text_color(p.text)
                        .child(format!("SSH Runner — {}", state.host_label)),
                )
                .child(
                    div()
                        .id("ssh-close")
                        .text_xs()
                        .text_color(p.text_muted)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                        .child("Esc"),
                ),
        )
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .id("ssh-log")
                        .h(px(280.0))
                        .p_3()
                        .overflow_y_scroll()
                        .rounded_sm()
                        .bg(p.surface_alt)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .when(state.log.is_empty(), |this| {
                            this.child(
                                div().text_xs().text_color(p.text_dim).child(
                                    "Reuses the active russh connection for one-shot commands.",
                                ),
                            )
                        })
                        .children(
                            state
                                .log
                                .iter()
                                .map(|line| div().text_xs().text_color(p.text).child(line.clone())),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.surface_alt)
                                .border_1()
                                .border_color(p.border_active)
                                .text_xs()
                                .text_color(if state.draft.is_empty() {
                                    p.text_dim
                                } else {
                                    p.text
                                })
                                .child(format!("$ {prompt_text}")),
                        )
                        .child(
                            div()
                                .id("ssh-run")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.accent_bg)
                                .text_xs()
                                .text_color(gpui::white())
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_ssh_command(cx);
                                }))
                                .child(if state.running { "Running..." } else { "Run" }),
                        ),
                ),
        )
}
