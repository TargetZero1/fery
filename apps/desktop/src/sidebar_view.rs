use crate::app::FeryApp;
use crate::connect::{PaneSource, default_local_root};
use crate::theme::Palette;
use gpui::{Context, div, prelude::*, px};

pub fn render_sidebar(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    let profiles = app.profiles.clone();
    let active_pane = app.active_pane;

    div()
        .w(px(210.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .rounded_md()
        .overflow_hidden()
        .child(
            div()
                .h(px(34.0))
                .px_3()
                .flex()
                .items_center()
                .justify_between()
                .bg(p.header_bg)
                .border_b_1()
                .border_color(p.border)
                .text_xs()
                .text_color(p.text)
                .child("Connections")
                .child(
                    div()
                        .text_color(p.text_muted)
                        .child(format!("Pane {}", if active_pane == 0 { "L" } else { "R" })),
                ),
        )
        .child(
            div()
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .id("sidebar-local-home")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.surface_alt)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .text_color(p.text)
                        .cursor_pointer()
                        .hover(move |s| s.border_color(p.accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let pane = this.active_pane;
                            this.connect_pane(pane, PaneSource::Local(default_local_root()), cx);
                        }))
                        .child("Local Home"),
                )
                .child(
                    div()
                        .id("sidebar-new-profile")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.surface_alt)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .text_color(p.text)
                        .cursor_pointer()
                        .hover(move |s| s.border_color(p.accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_new_profile_modal(cx);
                        }))
                        .child("+ New Profile"),
                )
                .child(
                    div()
                        .id("sidebar-import-btn")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.accent_bg)
                        .text_xs()
                        .text_color(gpui::white())
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_importer_modal(cx);
                        }))
                        .child("Import Profiles..."),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .when(profiles.is_empty(), |this| {
                    this.child(
                        div()
                            .px_1()
                            .py_2()
                            .text_xs()
                            .text_color(p.text_dim)
                            .child("No saved profiles yet. Import from SSH, AWS, or FileZilla."),
                    )
                })
                .children(profiles.into_iter().enumerate().map(|(idx, profile)| {
                    let badge = profile.protocol.as_str().to_uppercase();
                    let name = profile.name.clone();
                    let name_for_del = profile.name.clone();
                    let src = PaneSource::Profile(Box::new(profile));

                    div()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.surface_alt)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .id(("prof-open", idx))
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let pane = this.active_pane;
                                    this.connect_pane(pane, src.clone(), cx);
                                }))
                                .child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(p.surface)
                                        .text_xs()
                                        .text_color(p.accent)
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
                                        .child(name),
                                ),
                        )
                        .child(
                            div()
                                .id(("prof-del", idx))
                                .px_1()
                                .text_xs()
                                .text_color(p.text_dim)
                                .cursor_pointer()
                                .hover(move |s| s.text_color(p.danger))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_profile(&name_for_del, cx);
                                }))
                                .child("×"),
                        )
                })),
        )
        .child(
            div()
                .p_2()
                .border_t_1()
                .border_color(p.border)
                .text_xs()
                .text_color(p.text_dim)
                .child("Secrets stay in AuthRef only"),
        )
}
