use crate::app::FeryApp;
use crate::state::{JobStatus, format_size};
use crate::theme::Palette;
use gpui::{Context, div, prelude::*, px};

pub fn render_queue(app: &FeryApp, p: Palette, cx: &mut Context<FeryApp>) -> impl IntoElement {
    let peak = app.throughput.peak();
    let latest = app.throughput.latest();
    let samples: Vec<f64> = app.throughput.samples().iter().copied().collect();

    div()
        .h(px(176.0))
        .w_full()
        .flex()
        .flex_col()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .rounded_md()
        .overflow_hidden()
        .child(
            div()
                .h(px(30.0))
                .px_3()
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
                        .gap_3()
                        .text_xs()
                        .text_color(p.text)
                        .child(format!("Transfer Queue ({})", app.queue.len()))
                        .child(
                            div()
                                .text_color(p.accent)
                                .child(format!("{latest:.2} MiB/s")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex().items_end().gap(px(2.0)).h(px(18.0)).children(
                            samples.into_iter().map(|val| {
                                let ratio = (val / peak).clamp(0.08, 1.0) as f32;
                                div().w(px(3.0)).h(px(18.0 * ratio)).bg(if val > 0.01 {
                                    p.accent
                                } else {
                                    p.border
                                })
                            }),
                        ))
                        .child(
                            div()
                                .id("queue-clear-done")
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .text_xs()
                                .text_color(p.text_muted)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_finished_jobs(cx);
                                }))
                                .child("Clear Done"),
                        ),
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
                .gap_1p5()
                .when(app.queue.is_empty(), |this| {
                    this.child(
                        div().px_2().py_3().text_xs().text_color(p.text_dim).child(
                            "Queue is empty. Drag a file between panes or press F5 to copy.",
                        ),
                    )
                })
                .children(app.queue.iter().rev().take(6).map(|job| {
                    let id = job.id;
                    let ratio = job.progress_ratio();
                    let (status_label, status_color) = match &job.status {
                        JobStatus::Running => ("Running".to_string(), p.accent),
                        JobStatus::Paused => ("Paused".to_string(), p.warn),
                        JobStatus::Done => ("Done".to_string(), p.success),
                        JobStatus::Cancelled => ("Cancelled".to_string(), p.text_muted),
                        JobStatus::Failed(e) => (format!("Failed: {e}"), p.danger),
                    };
                    let verify_tag = if job.verify { " [BLAKE3]" } else { "" };
                    let bytes_txt = format!(
                        "{} / {} ({}/{})",
                        format_size(job.bytes_done, false),
                        format_size(job.bytes_total, false),
                        job.files_done,
                        job.files_total
                    );

                    div()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.surface_alt)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_color(p.text)
                                        .child(format!("{}{verify_tag}", job.label)),
                                )
                                .child(div().text_color(p.text_muted).child(bytes_txt))
                                .child(
                                    div()
                                        .max_w(px(180.0))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_color(status_color)
                                        .child(status_label),
                                )
                                .when(job.status == JobStatus::Running, |this| {
                                    this.child(small_btn(
                                        ("pause", id),
                                        "Pause",
                                        p,
                                        cx.listener(move |this, _, _, cx| {
                                            this.pause_job(id, cx);
                                        }),
                                    ))
                                })
                                .when(job.status == JobStatus::Paused, |this| {
                                    this.child(small_btn(
                                        ("resume", id),
                                        "Resume",
                                        p,
                                        cx.listener(move |this, _, _, cx| {
                                            this.resume_job(id, cx);
                                        }),
                                    ))
                                })
                                .when(
                                    matches!(job.status, JobStatus::Running | JobStatus::Paused),
                                    |this| {
                                        this.child(small_btn(
                                            ("cancel", id),
                                            "Cancel",
                                            p,
                                            cx.listener(move |this, _, _, cx| {
                                                this.cancel_job(id, cx);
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
                                        this.child(small_btn(
                                            ("retry", id),
                                            "Retry",
                                            p,
                                            cx.listener(move |this, _, _, cx| {
                                                this.retry_job(id, cx);
                                            }),
                                        ))
                                    },
                                ),
                        )
                        .child(
                            div()
                                .h(px(4.0))
                                .w_full()
                                .bg(p.surface)
                                .rounded_sm()
                                .overflow_hidden()
                                .child(div().h_full().w(gpui::relative(ratio)).bg(status_color)),
                        )
                })),
        )
}

fn small_btn(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    p: Palette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .text_color(p.text)
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}
