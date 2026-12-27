use crate::app::FeryApp;
use crate::icons::icon;
use crate::modals_view::modal_header;
use crate::state::format_size;
use crate::theme::{Palette, mono_font};
use crate::ui::{primary_btn, secondary_btn, toggle_switch};
use fery_core::StorageBackend;
use fery_transfer::{SyncAction, SyncPlan};
use gpui::{Context, FontWeight, div, prelude::*, px};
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
        .child(modal_header(
            "icons/sync.svg",
            format!("Sync Diff  ·  {} → {}", state.src_label, state.dst_label),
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
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(delta_chip(
                                    format!("+{up} upload"),
                                    p.success,
                                    p.success_soft,
                                ))
                                .child(delta_chip(format!("~{upd} update"), p.warn, p.warn_soft))
                                .child(delta_chip(
                                    format!("={skip} skip"),
                                    p.text_muted,
                                    p.surface_hover,
                                ))
                                .child(delta_chip(
                                    format!("-{del} delete"),
                                    p.danger,
                                    p.danger_soft,
                                )),
                        )
                        .child(
                            div()
                                .font_family(mono_font())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.accent_text)
                                .child(total_bytes),
                        ),
                )
                .when(state.loading, |this| {
                    this.child(
                        div()
                            .p_4()
                            .rounded_lg()
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Scanning source and destination trees..."),
                    )
                })
                .when_some(state.error.clone(), |this, err| {
                    this.child(
                        div()
                            .p_3()
                            .rounded_lg()
                            .bg(p.danger_soft)
                            .text_xs()
                            .text_color(p.danger)
                            .child(err),
                    )
                })
                .when(!state.loading && state.plan.items.is_empty(), |this| {
                    this.child(
                        div()
                            .p_4()
                            .rounded_lg()
                            .bg(p.surface)
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Both sides are empty."),
                    )
                })
                .when(!state.loading && !state.plan.items.is_empty(), |this| {
                    this.child(
                        div()
                            .id("sync-scroll")
                            .max_h(px(290.0))
                            .overflow_y_scroll()
                            .rounded_lg()
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .children(state.plan.items.iter().take(120).enumerate().map(
                                |(ix, item)| {
                                    let (tag, color) = match item.action {
                                        SyncAction::Upload => ("+", p.success),
                                        SyncAction::Update => ("~", p.warn),
                                        SyncAction::Skip => ("=", p.text_muted),
                                        SyncAction::DeleteExtra => ("-", p.danger),
                                    };
                                    let size_txt = match item.action {
                                        SyncAction::DeleteExtra => {
                                            format_size(item.dst_size.unwrap_or(0), false)
                                        }
                                        _ => format_size(item.src_size, false),
                                    };
                                    div()
                                        .h(px(30.0))
                                        .px_3()
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .bg(if ix % 2 == 1 { p.row_alt } else { p.surface })
                                        .border_b_1()
                                        .border_color(p.border)
                                        .child(
                                            div()
                                                .w(px(14.0))
                                                .font_family(mono_font())
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(color)
                                                .child(tag),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .font_family(mono_font())
                                                .text_size(px(11.5))
                                                .text_color(p.text)
                                                .child(item.rel_path.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex_none()
                                                .font_family(mono_font())
                                                .text_size(px(11.0))
                                                .text_color(p.text_muted)
                                                .child(size_txt),
                                        )
                                },
                            )),
                    )
                })
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(toggle_switch(
                                    "sync-toggle-del",
                                    state.delete_extra,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_sync_delete_extra(cx);
                                    }),
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child("Delete extra files on destination"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(secondary_btn(
                                    "sync-cancel",
                                    "Close",
                                    p,
                                    cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                ))
                                .when(can_apply, |this| {
                                    this.child(primary_btn(
                                        "sync-apply",
                                        Some("icons/check.svg"),
                                        "Apply Sync",
                                        p,
                                        cx.listener(|this, _, _, cx| this.apply_sync_diff(cx)),
                                    ))
                                }),
                        ),
                ),
        )
        .when(state.loading, |this| {
            this.child(
                div()
                    .hidden()
                    .child(icon("icons/refresh.svg", 12.0, p.text_muted)),
            )
        })
}

fn delta_chip(text: String, fg: gpui::Hsla, bg: gpui::Hsla) -> impl IntoElement {
    div()
        .px_2()
        .py(px(3.0))
        .rounded_full()
        .bg(bg)
        .font_family(mono_font())
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(text)
}
