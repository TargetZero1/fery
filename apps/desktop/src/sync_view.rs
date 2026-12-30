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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SyncDiffField {
    #[default]
    None,
    Excludes,
    MaxDelete,
}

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
    pub exclude_draft: String,
    pub max_delete_draft: String,
    pub active_field: SyncDiffField,
    pub loading: bool,
    pub plan: SyncPlan,
    pub error: Option<String>,
}

/// Split comma- or semicolon-separated exclude glob patterns, trimming whitespace
/// and dropping empty or control-character-bearing entries.
pub fn parse_exclude_patterns(raw: &str) -> Vec<String> {
    raw.split([',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .map(ToOwned::to_owned)
        .collect()
}

/// Parse optional max-delete cap: empty string means no cap (`Ok(None)`).
pub fn parse_max_delete(raw: &str) -> std::result::Result<Option<usize>, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<usize>()
        .map(Some)
        .map_err(|_| "Max delete must be a non-negative integer")
}

/// Return `Some((planned, limit))` when deletions exceed the configured cap.
pub fn max_delete_exceeded(del_count: usize, raw_limit: &str) -> Option<(usize, usize)> {
    match parse_max_delete(raw_limit) {
        Ok(Some(limit)) if del_count > limit => Some((del_count, limit)),
        _ => None,
    }
}

pub fn render_sync_diff(
    state: &SyncDiffState,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let (up, upd, skip, del) = state.plan.counts();
    let total_bytes = format_size(state.plan.transfer_bytes(), false);
    let max_del_parsed = parse_max_delete(&state.max_delete_draft);
    let blocked = if state.delete_extra {
        max_delete_exceeded(del, &state.max_delete_draft)
    } else {
        None
    };
    let can_apply =
        !state.loading && (up + upd + del > 0) && blocked.is_none() && max_del_parsed.is_ok();
    let active_excludes = parse_exclude_patterns(&state.exclude_draft);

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
                .child(render_filter_bar(state, blocked.is_some() || max_del_parsed.is_err(), p, cx))
                .when_some(blocked, |this, (planned, limit)| {
                    this.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(p.danger_soft)
                            .border_1()
                            .border_color(p.danger)
                            .text_size(px(11.0))
                            .text_color(p.danger)
                            .child(format!(
                                "Blocked: {planned} planned delete(s) exceed max delete ({limit}). Raise the limit, add excludes, or disable Delete extra."
                            )),
                    )
                })
                .when_some(max_del_parsed.err(), |this, msg| {
                    this.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(p.warn_soft)
                            .text_size(px(11.0))
                            .text_color(p.warn)
                            .child(msg),
                    )
                })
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
                            .child(if active_excludes.is_empty() {
                                "Both sides are empty."
                            } else {
                                "No matching entries after exclude filters."
                            }),
                    )
                })
                .when(!state.loading && !state.plan.items.is_empty(), |this| {
                    this.child(
                        div()
                            .id("sync-scroll")
                            .max_h(px(228.0))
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

fn render_filter_bar(
    state: &SyncDiffState,
    max_del_alert: bool,
    p: Palette,
    cx: &mut Context<FeryApp>,
) -> impl IntoElement {
    let excl_active = state.active_field == SyncDiffField::Excludes;
    let max_active = state.active_field == SyncDiffField::MaxDelete;
    let excl_text = state.exclude_draft.clone();
    let max_text = state.max_delete_draft.clone();

    div()
        .flex()
        .items_end()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .child("Exclude globs (comma-separated)"),
                )
                .child(
                    div()
                        .id("sync-exclude-input")
                        .h(px(30.0))
                        .px_2p5()
                        .rounded_md()
                        .bg(p.surface)
                        .border_1()
                        .border_color(if excl_active { p.accent } else { p.border })
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .cursor_text()
                        .font_family(mono_font())
                        .text_size(px(11.0))
                        .text_color(if excl_text.is_empty() {
                            p.text_muted
                        } else {
                            p.text
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.select_sync_field(SyncDiffField::Excludes, cx);
                        }))
                        .child(if excl_text.is_empty() {
                            "*.log, node_modules, *.bak".to_string()
                        } else {
                            excl_text
                        }),
                ),
        )
        .child(
            div()
                .w(px(112.0))
                .flex_none()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if max_del_alert {
                            p.danger
                        } else {
                            p.text_muted
                        })
                        .child("Max delete"),
                )
                .child(
                    div()
                        .id("sync-max-del-input")
                        .h(px(30.0))
                        .px_2p5()
                        .rounded_md()
                        .bg(p.surface)
                        .border_1()
                        .border_color(if max_del_alert {
                            p.danger
                        } else if max_active {
                            p.accent
                        } else {
                            p.border
                        })
                        .flex()
                        .items_center()
                        .cursor_text()
                        .font_family(mono_font())
                        .text_size(px(11.0))
                        .text_color(if max_text.is_empty() {
                            p.text_muted
                        } else {
                            p.text
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.select_sync_field(SyncDiffField::MaxDelete, cx);
                        }))
                        .child(if max_text.is_empty() {
                            "unlimited".to_string()
                        } else {
                            max_text
                        }),
                ),
        )
        .child(secondary_btn(
            "sync-rescan",
            "Rescan",
            p,
            cx.listener(|this, _, _, cx| this.rescan_sync_diff(cx)),
        ))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_exclude_patterns_splits_trims_and_ignores_empty_or_control() {
        assert_eq!(parse_exclude_patterns(""), Vec::<String>::new());
        assert_eq!(
            parse_exclude_patterns(" *.log , node_modules ; *.bak, , bad\npat "),
            vec!["*.log", "node_modules", "*.bak"]
        );
    }

    #[test]
    fn parse_max_delete_and_exceeded_tripwire() {
        assert_eq!(parse_max_delete(""), Ok(None));
        assert_eq!(parse_max_delete("  "), Ok(None));
        assert_eq!(parse_max_delete("0"), Ok(Some(0)));
        assert_eq!(parse_max_delete(" 25 "), Ok(Some(25)));
        assert!(parse_max_delete("-1").is_err());
        assert!(parse_max_delete("abc").is_err());

        assert_eq!(max_delete_exceeded(3, ""), None);
        assert_eq!(max_delete_exceeded(3, "3"), None);
        assert_eq!(max_delete_exceeded(4, "3"), Some((4, 3)));
        assert_eq!(max_delete_exceeded(1, "0"), Some((1, 0)));
    }
}
