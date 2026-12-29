use crate::app::FeryApp;
use crate::history::HistoryStatus;
use crate::icons::icon;
use crate::state::{JobStatus, format_epoch_utc, format_size};
use crate::theme::{Palette, mono_font};
use crate::ui::{ghost_btn, icon_btn};
use gpui::{Context, FontWeight, div, prelude::*, px};

pub fn render_queue(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    let peak = app.throughput.peak();
    let latest = app.throughput.latest();
    let samples: Vec<f64> = app.throughput.samples().iter().copied().collect();
    let show_history = app.show_history;
    let hist_count = app.history.entries.len();
    let hist_label = format!("History ({hist_count})");

    div()
        .h(px(164.0))
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .bg(p.sidebar_bg)
        .border_t_1()
        .border_color(p.border)
        .child(
            div()
                .h(px(36.0))
                .px_3()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(icon("icons/layers.svg", 14.0, p.text_secondary))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child("Transfers"),
                        )
                        .child(
                            div()
                                .px_1p5()
                                .py(px(1.0))
                                .rounded_full()
                                .bg(p.surface_hover)
                                .font_family(mono_font())
                                .text_size(px(10.0))
                                .text_color(p.text_muted)
                                .child(app.queue.len().to_string()),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(p.accent_soft)
                                .font_family(mono_font())
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.accent_text)
                                .child(format!("{latest:.1} MiB/s")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().flex().items_end().gap(px(2.0)).h(px(20.0)).children(
                            samples.into_iter().map(|val| {
                                let ratio = (val / peak).clamp(0.10, 1.0) as f32;
                                div().w(px(3.0)).h(px(20.0 * ratio)).rounded_t_sm().bg(
                                    if val > 0.01 {
                                        p.accent
                                    } else {
                                        p.border_strong
                                    },
                                )
                            }),
                        ))
                        .child(ghost_btn(
                            "queue-history-toggle",
                            "icons/layers.svg",
                            if show_history {
                                "Active Queue".to_string()
                            } else {
                                hist_label
                            },
                            p,
                            cx.listener(|this, _, _, cx| {
                                this.show_history = !this.show_history;
                                cx.notify();
                            }),
                        ))
                        .child(if show_history {
                            ghost_btn(
                                "queue-clear-history",
                                "icons/trash.svg",
                                "Clear History",
                                p,
                                cx.listener(|this, _, _, cx| this.clear_history(cx)),
                            )
                            .into_any_element()
                        } else {
                            ghost_btn(
                                "queue-clear-done",
                                "icons/trash.svg",
                                "Clear Done",
                                p,
                                cx.listener(|this, _, _, cx| this.clear_finished_jobs(cx)),
                            )
                            .into_any_element()
                        }),
                ),
        )
        .child(if show_history {
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .p_2p5()
                .flex()
                .flex_col()
                .gap_1p5()
                .when(app.history.entries.is_empty(), |this| {
                    this.child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("No completed transfers recorded yet."),
                    )
                })
                .children(app.history.entries.iter().rev().take(5).map(|item| {
                    let (st_label, st_color, st_bg) = match item.status {
                        HistoryStatus::Done => ("Done", p.success, p.success_soft),
                        HistoryStatus::Cancelled => ("Cancelled", p.text_muted, p.surface_hover),
                        HistoryStatus::Failed => ("Failed", p.danger, p.danger_soft),
                    };
                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_lg()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .flex_none()
                                .font_family(mono_font())
                                .text_size(px(10.5))
                                .text_color(p.text_muted)
                                .child(format_epoch_utc(item.timestamp_epoch_secs)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_xs()
                                .text_color(p.text)
                                .child(item.label.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font_family(mono_font())
                                .text_size(px(10.5))
                                .text_color(p.text_muted)
                                .child(format!(
                                    "{} · {:.1} MiB/s",
                                    format_size(item.bytes_transferred, false),
                                    item.rate_mib_s
                                )),
                        )
                        .when(item.verified, |this| {
                            this.child(icon("icons/shield.svg", 11.0, p.success))
                        })
                        .child(
                            div()
                                .flex_none()
                                .px_2()
                                .py(px(1.5))
                                .rounded_full()
                                .bg(st_bg)
                                .text_size(px(10.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(st_color)
                                .child(st_label),
                        )
                }))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .p_2p5()
                .flex()
                .flex_col()
                .gap_2()
                .when(app.queue.is_empty(), |this| {
                    this.child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(icon("icons/arrow-right.svg", 14.0, p.text_muted))
                            .child("Drag a file between panes or press F5 to start a transfer."),
                    )
                })
                .children(app.queue.iter().rev().take(5).map(|job| {
                    let id = job.id;
                    let ratio = job.progress_ratio();
                    let (status_label, status_color, status_bg, status_icon) = match &job.status {
                        JobStatus::Running => (
                            "Running".to_string(),
                            p.accent_text,
                            p.accent_soft,
                            "icons/arrow-right.svg",
                        ),
                        JobStatus::Paused => {
                            ("Paused".to_string(), p.warn, p.warn_soft, "icons/pause.svg")
                        }
                        JobStatus::Done => (
                            "Done".to_string(),
                            p.success,
                            p.success_soft,
                            "icons/check.svg",
                        ),
                        JobStatus::Cancelled => (
                            "Cancelled".to_string(),
                            p.text_muted,
                            p.surface_hover,
                            "icons/x.svg",
                        ),
                        JobStatus::Failed(e) => (
                            format!("Failed: {e}"),
                            p.danger,
                            p.danger_soft,
                            "icons/x.svg",
                        ),
                    };
                    let bytes_txt = format!(
                        "{} / {}  ·  {}/{} files",
                        format_size(job.bytes_done, false),
                        format_size(job.bytes_total, false),
                        job.files_done,
                        job.files_total
                    );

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
                                .gap_2p5()
                                .child(icon(status_icon, 14.0, status_color))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child(job.label.clone()),
                                )
                                .when(job.verify, |this| {
                                    this.child(
                                        div()
                                            .flex_none()
                                            .px_1p5()
                                            .py(px(2.0))
                                            .rounded_sm()
                                            .bg(p.success_soft)
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .font_family(mono_font())
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.success)
                                            .child(icon("icons/shield.svg", 10.0, p.success))
                                            .child("BLAKE3"),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_none()
                                        .font_family(mono_font())
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(bytes_txt),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .max_w(px(180.0))
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(status_bg)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(status_color)
                                        .child(status_label),
                                )
                                .when(job.status == JobStatus::Running, |this| {
                                    this.child(icon_btn(
                                        ("pause", id),
                                        "icons/pause.svg",
                                        p.text_secondary,
                                        p,
                                        cx.listener(move |this, _, _, cx| this.pause_job(id, cx)),
                                    ))
                                })
                                .when(job.status == JobStatus::Paused, |this| {
                                    this.child(icon_btn(
                                        ("resume", id),
                                        "icons/play.svg",
                                        p.text_secondary,
                                        p,
                                        cx.listener(move |this, _, _, cx| this.resume_job(id, cx)),
                                    ))
                                })
                                .when(
                                    matches!(job.status, JobStatus::Running | JobStatus::Paused),
                                    |this| {
                                        this.child(icon_btn(
                                            ("cancel", id),
                                            "icons/x.svg",
                                            p.danger,
                                            p,
                                            cx.listener(move |this, _, _, cx| {
                                                this.cancel_job(id, cx)
                                            }),
                                        ))
                                    },
                                )
                                .when(
                                    matches!(
                                        job.status,
                                        JobStatus::Cancelled | JobStatus::Failed(_)
                                    ),
                                    |this| {
                                        this.child(icon_btn(
                                            ("retry", id),
                                            "icons/rotate-cw.svg",
                                            p.accent_text,
                                            p,
                                            cx.listener(move |this, _, _, cx| {
                                                this.retry_job(id, cx)
                                            }),
                                        ))
                                    },
                                ),
                        )
                        .child(
                            div()
                                .h(px(3.0))
                                .w_full()
                                .bg(p.surface_hover)
                                .rounded_full()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(ratio))
                                        .rounded_full()
                                        .bg(status_color),
                                ),
                        )
                }))
                .into_any_element()
        })
}
