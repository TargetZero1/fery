use crate::app::FeryApp;
use crate::modals_view::modal_header;
use crate::theme::{Palette, mono_font};
use crate::ui::primary_btn;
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
        .child(modal_header(
            "icons/terminal.svg",
            format!("SSH Runner  ·  {}", state.host_label),
            p,
            cx,
        ))
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .id("ssh-log")
                        .h(px(290.0))
                        .p_3()
                        .overflow_y_scroll()
                        .rounded_lg()
                        .bg(p.canvas)
                        .border_1()
                        .border_color(p.border)
                        .font_family(mono_font())
                        .text_size(px(11.5))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .when(state.log.is_empty(), |this| {
                            this.child(
                                div().text_color(p.text_muted).child(
                                    "Reuses the active russh session for one-shot commands.",
                                ),
                            )
                        })
                        .children(state.log.iter().map(|line| {
                            div()
                                .text_color(if line.starts_with('$') {
                                    p.accent_text
                                } else {
                                    p.text
                                })
                                .child(line.clone())
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .h(px(32.0))
                                .px_3()
                                .rounded_lg()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.accent)
                                .flex()
                                .items_center()
                                .font_family(mono_font())
                                .text_size(px(12.0))
                                .text_color(if state.draft.is_empty() {
                                    p.text_muted
                                } else {
                                    p.text
                                })
                                .child(format!("$ {prompt_text}")),
                        )
                        .child(primary_btn(
                            "ssh-run",
                            Some("icons/play.svg"),
                            if state.running { "Running" } else { "Run" },
                            p,
                            cx.listener(|this, _, _, cx| this.run_ssh_command(cx)),
                        )),
                ),
        )
}
