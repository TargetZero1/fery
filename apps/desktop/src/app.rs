use crate::connect::{PaneSource, default_local_root, open_pane_backend};
use crate::modals_view::render_modal;
use crate::pane_view::render_pane;
use crate::queue_view::render_queue;
use crate::runtime::TokioBridge;
use crate::settings::AppSettings;
use crate::sidebar_view::render_sidebar;
use crate::state::{ActiveModal, PaneState, QueueItem, SortKey, ThroughputHistory, parent_path};
use crate::theme::Palette;
use fery_core::{Entry, ProfileStore, RemoteProfile, StorageBackend};
use gpui::{Context, FocusHandle, KeyDownEvent, ScrollStrategy, Window, div, prelude::*, px};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

pub(crate) type ListResult = Result<(Arc<dyn StorageBackend>, Vec<Entry>), String>;

pub struct FeryApp {
    pub(crate) bridge: TokioBridge,
    focus_handle: FocusHandle,
    pub settings: AppSettings,
    pub profiles: Vec<RemoteProfile>,
    pub panes: [PaneState; 2],
    pub active_pane: usize,
    pub queue: Vec<QueueItem>,
    pub throughput: ThroughputHistory,
    pub show_queue: bool,
    pub modal: ActiveModal,
    pub status_banner: String,
    pub(crate) next_job_id: u64,
    smoke_test: bool,
    smoke_done: bool,
}

impl FeryApp {
    pub fn new(bridge: TokioBridge, smoke_test: bool, cx: &mut Context<Self>) -> Self {
        let settings = AppSettings::load_default();
        let profiles = ProfileStore::default_location()
            .and_then(|s| s.load_all())
            .unwrap_or_default();
        let home = default_local_root();
        let mut app = Self {
            bridge,
            focus_handle: cx.focus_handle(),
            settings,
            profiles,
            panes: [
                PaneState::new(PaneSource::Local(home.clone())),
                PaneState::new(PaneSource::Local(home)),
            ],
            active_pane: 0,
            queue: Vec::new(),
            throughput: ThroughputHistory::new(),
            show_queue: true,
            modal: ActiveModal::None,
            status_banner: "Ready".to_string(),
            next_job_id: 1,
            smoke_test,
            smoke_done: false,
        };
        if !smoke_test {
            let left_src = app.panes[0].source.clone();
            let right_src = app.panes[1].source.clone();
            app.connect_pane(0, left_src, cx);
            app.connect_pane(1, right_src, cx);
        }
        app
    }

    pub fn connect_pane(&mut self, pane_idx: usize, source: PaneSource, cx: &mut Context<Self>) {
        self.panes[pane_idx].source = source.clone();
        self.panes[pane_idx].loading = true;
        self.panes[pane_idx].error = None;
        self.status_banner = format!("Connecting {}...", source.display_label());
        cx.notify();

        let (tx, rx) = mpsc::channel::<ListResult>(1);
        self.bridge.spawn(async move {
            let outcome = match open_pane_backend(&source).await {
                Ok(backend) => match backend.list("").await {
                    Ok(entries) => Ok((backend, entries)),
                    Err(e) => Err(e.to_string()),
                },
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(outcome).await;
        });

        self.spawn_pane_result(pane_idx, String::new(), true, rx, cx);
    }

    pub fn navigate_pane(&mut self, pane_idx: usize, path: String, cx: &mut Context<Self>) {
        let Some(backend) = self.panes[pane_idx].backend.clone() else {
            return;
        };
        self.panes[pane_idx].loading = true;
        self.panes[pane_idx].error = None;
        cx.notify();

        let (tx, rx) = mpsc::channel::<ListResult>(1);
        let path_for_io = path.clone();
        self.bridge.spawn(async move {
            let res = backend
                .list(&path_for_io)
                .await
                .map(|entries| (backend, entries))
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        self.spawn_pane_result(pane_idx, path, false, rx, cx);
    }

    fn spawn_pane_result(
        &mut self,
        pane_idx: usize,
        path: String,
        reset_path: bool,
        mut rx: mpsc::Receiver<ListResult>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let Some(result) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                let pane = &mut app.panes[pane_idx];
                pane.loading = false;
                match result {
                    Ok((backend, entries)) => {
                        pane.backend = Some(backend);
                        pane.current_path = if reset_path { String::new() } else { path };
                        pane.entries = entries;
                        pane.selected = None;
                        pane.error = None;
                        pane.recompute_visible(app.settings.show_hidden, "");
                        app.status_banner = format!("Loaded {}", pane.source.display_label());
                    }
                    Err(err) => {
                        pane.error = Some(err.clone());
                        app.status_banner = format!("Error: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_pane(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        let path = self.panes[pane_idx].current_path.clone();
        self.navigate_pane(pane_idx, path, cx);
    }

    pub fn go_up(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        let up = parent_path(&self.panes[pane_idx].current_path);
        self.navigate_pane(pane_idx, up, cx);
    }

    pub fn sort_pane(&mut self, pane_idx: usize, key: SortKey, cx: &mut Context<Self>) {
        self.panes[pane_idx].toggle_sort(key, self.settings.show_hidden, "");
        cx.notify();
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;

        if let ActiveModal::NewFolder { pane, draft } = &mut self.modal {
            match key {
                "escape" => self.modal = ActiveModal::None,
                "enter" => {
                    let (p, d) = (*pane, draft.clone());
                    self.confirm_new_folder(p, d, cx);
                    return;
                }
                "backspace" => {
                    draft.pop();
                }
                k if k.len() == 1 && !ctrl => draft.push_str(k),
                _ => {}
            }
            cx.notify();
            return;
        }

        if key == "escape" {
            self.close_modal(cx);
            return;
        }
        if ctrl && key == "k" {
            self.modal = ActiveModal::Palette;
            cx.notify();
            return;
        }
        if ctrl && key == "," {
            self.modal = ActiveModal::Settings;
            cx.notify();
            return;
        }
        if ctrl && key == "i" {
            self.open_importer_modal(cx);
            return;
        }
        if ctrl && key == "t" {
            self.toggle_theme(cx);
            return;
        }
        if ctrl && key == "j" {
            self.show_queue = !self.show_queue;
            cx.notify();
            return;
        }
        if !matches!(self.modal, ActiveModal::None) {
            return;
        }

        match key {
            "tab" => {
                self.active_pane = 1 - self.active_pane;
                cx.notify();
            }
            "up" => {
                let p = &mut self.panes[self.active_pane];
                if let Some(ix) = p.selected {
                    let next = ix.saturating_sub(1);
                    p.selected = Some(next);
                    p.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
                    cx.notify();
                }
            }
            "down" => {
                let p = &mut self.panes[self.active_pane];
                let len = p.visible.len();
                if len > 0 {
                    let next = p.selected.map(|ix| (ix + 1).min(len - 1)).unwrap_or(0);
                    p.selected = Some(next);
                    p.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
                    cx.notify();
                }
            }
            "enter" => {
                let target = self.panes[self.active_pane]
                    .selected_entry()
                    .filter(|e| e.is_dir())
                    .map(|e| e.path.clone());
                if let Some(dir) = target {
                    self.navigate_pane(self.active_pane, dir, cx);
                }
            }
            "backspace" => self.go_up(self.active_pane, cx),
            "f5" => self.copy_selected_between(self.active_pane, 1 - self.active_pane, cx),
            "f6" => self.refresh_pane(self.active_pane, cx),
            _ => {}
        }
    }
}

impl Render for FeryApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.smoke_test && !self.smoke_done {
            self.smoke_done = true;
            cx.spawn(async move |_, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        }

        let p = Palette::for_mode(self.settings.theme);
        let theme_label = self.settings.theme.label();
        let banner = self.status_banner.clone();

        div()
            .id("fery-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .bg(p.app_bg)
            .child(
                div()
                    .h(px(36.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .rounded_md()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().text_sm().text_color(p.text).child("Fery"))
                            .child(div().text_xs().text_color(p.text_muted).child(banner)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(top_btn(
                                "tb-palette",
                                "Palette (Ctrl+K)",
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.modal = ActiveModal::Palette;
                                    cx.notify();
                                }),
                            ))
                            .child(top_btn(
                                "tb-settings",
                                "Settings",
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.modal = ActiveModal::Settings;
                                    cx.notify();
                                }),
                            ))
                            .child(top_btn(
                                "tb-theme",
                                theme_label,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.toggle_theme(cx);
                                }),
                            ))
                            .child(top_btn(
                                "tb-queue",
                                "Queue",
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.show_queue = !this.show_queue;
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(render_sidebar(self, p, cx))
                    .child(render_pane(self, 0, p, cx))
                    .child(render_pane(self, 1, p, cx)),
            )
            .when(self.show_queue, |this| {
                this.child(render_queue(self, p, cx))
            })
            .when(!matches!(self.modal, ActiveModal::None), |this| {
                this.child(render_modal(self, p, cx))
            })
    }
}

fn top_btn(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    p: Palette,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded_sm()
        .bg(p.surface_alt)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.border_color(p.accent))
        .on_click(on_click)
        .child(label)
}
