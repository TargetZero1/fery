use crate::app::FeryApp;
use crate::state::format_size;
use crate::theme::Palette;
use fery_core::StorageBackend;
use fery_transfer::{SyncAction, SyncPlan};
use gpui::{Context, div, prelude::*, px};
use std::sync::Arc;

#[derive(Clone)]
pub struct SyncDiffState {
    pub src_pane: usize,
    pub dst_pane: usize,
    pub src_label: String,
    pub dst_label: String,
    pub src_backend: Arc<dyn StorageBackend>,
    pub dst_backend: Arc<dyn StorageBackend>,
    pub delete_extra: bool,
    pub verify_hash: bool,
    pub loading: bool,
    pub plan: SyncPlan,
    pub error: Option<String>,
}

pub fn render_sync_diff(
    state: &SyncDiffState,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let (up, upd, skip, del) = state.plan.counts();
    let total_bytes = format_size(state.plan.transfer_bytes(), false);
    let can_apply = !state.loading && (up + upd + del > 0);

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
                .child(div().text_xs().text_color(p.text).child(format!(
                    "Sync Diff: {} → {}",
                    state.src_label, state.dst_label
                )))
                .child(
                    div()
                        .id("sync-close")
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
                        .flex()
                        .items_center()
                        .gap_3()
                        .text_xs()
                        .child(div().text_color(p.success).child(format!("+{up} upload")))
                        .child(div().text_color(p.warn).child(format!("~{upd} update")))
                        .child(
                            div()
                                .text_color(p.text_muted)
                                .child(format!("={skip} skip")),
                        )
                        .child(div().text_color(p.danger).child(format!("-{del} delete")))
                        .child(div().text_color(p.accent).child(format!("({total_bytes})"))),
                )
                .when(state.loading, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Scanning source and destination trees..."),
                    )
                })
                .when_some(state.error.clone(), |this, err| {
                    this.child(div().text_xs().text_color(p.danger).child(err))
                })
                .when(!state.loading && state.plan.items.is_empty(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Both sides are empty."),
                    )
                })
                .when(!state.loading && !state.plan.items.is_empty(), |this| {
                    this.child(
                        div()
                            .id("sync-scroll")
                            .max_h(px(280.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(state.plan.items.iter().take(120).map(|item| {
                                let (tag, color) = match item.action {
                                    SyncAction::Upload => ("+", p.success),
                                    SyncAction::Update => ("~", p.warn),
                                    SyncAction::Skip => ("=", p.text_dim),
                                    SyncAction::DeleteExtra => ("-", p.danger),
                                };
                                let size_txt = match item.action {
                                    SyncAction::DeleteExtra => {
                                        format_size(item.dst_size.unwrap_or(0), false)
                                    }
                                    _ => format_size(item.src_size, false),
                                };
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .bg(p.surface_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_xs()
                                    .child(div().w(px(14.0)).text_color(color).child(tag))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_color(p.text)
                                            .child(item.rel_path.clone()),
                                    )
                                    .child(div().text_color(p.text_muted).child(size_txt))
                            })),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .id("sync-toggle-del")
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(p.surface_alt)
                                .border_1()
                                .border_color(if state.delete_extra {
                                    p.danger
                                } else {
                                    p.border
                                })
                                .text_xs()
                                .text_color(if state.delete_extra {
                                    p.danger
                                } else {
                                    p.text_muted
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_sync_delete_extra(cx);
                                }))
                                .child(if state.delete_extra {
                                    "Delete extras: ON"
                                } else {
                                    "Delete extras: OFF"
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .id("sync-cancel")
                                        .px_3()
                                        .py_1()
                                        .rounded_sm()
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(p.text)
                                        .cursor_pointer()
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                        )
                                        .child("Close"),
                                )
                                .when(can_apply, |this| {
                                    this.child(
                                        div()
                                            .id("sync-apply")
                                            .px_3()
                                            .py_1()
                                            .rounded_sm()
                                            .bg(p.accent_bg)
                                            .text_xs()
                                            .text_color(gpui::white())
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.apply_sync_diff(cx);
                                            }))
                                            .child("Apply Sync"),
                                    )
                                }),
                        ),
                ),
        )
}
