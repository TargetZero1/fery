use crate::connect::{PaneSource, default_local_root, open_pane_backend};
use crate::demo::seed_demo_workspace;
use crate::edit_on_save::EditWatchHandle;
use crate::history::TransferHistory;
use crate::icons::icon;
use crate::modals_view::render_modal;
use crate::pane_view::render_pane;
use crate::queue_view::render_queue;
use crate::runtime::TokioBridge;
use crate::settings::AppSettings;
use crate::sidebar_view::render_sidebar;
use crate::state::{ActiveModal, PaneState, QueueItem, SortKey, ThroughputHistory, parent_path};
use crate::theme::{Palette, ThemeMode, ui_font};
use crate::ui::{ghost_btn, icon_btn, kbd_pill};
use fery_core::{Entry, ProfileStore, RemoteProfile, StorageBackend};
use gpui::{Context, FocusHandle, FontWeight, Window, div, prelude::*, px};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

pub(crate) type ListResult = Result<(Arc<dyn StorageBackend>, Vec<Entry>), String>;

pub struct LaunchConfig {
    pub smoke_test: bool,
    pub demo: bool,
    pub theme: Option<ThemeMode>,
    pub modal: Option<String>,
}

pub struct FeryApp {
    pub(crate) bridge: TokioBridge,
    focus_handle: FocusHandle,
    pub settings: AppSettings,
    pub profiles: Vec<RemoteProfile>,
    pub panes: [PaneState; 2],
    pub active_pane: usize,
    pub queue: Vec<QueueItem>,
    pub history: TransferHistory,
    pub show_history: bool,
    pub throughput: ThroughputHistory,
    pub show_queue: bool,
    pub modal: ActiveModal,
    pub palette_selected: usize,
    pub filter_query: String,
    pub filter_active: bool,
    pub edit_watchers: Vec<EditWatchHandle>,
    pub status_banner: String,
    pub(crate) next_job_id: u64,
    smoke_test: bool,
    smoke_done: bool,
}

impl FeryApp {
    pub fn new(bridge: TokioBridge, cfg: LaunchConfig, cx: &mut Context<Self>) -> Self {
        let mut settings = AppSettings::load_default();
        if let Some(t) = cfg.theme {
            settings.theme = t;
        }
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
            history: TransferHistory::load_default(),
            show_history: false,
            throughput: ThroughputHistory::new(),
            show_queue: true,
            modal: ActiveModal::None,
            palette_selected: 0,
            filter_query: String::new(),
            filter_active: false,
            edit_watchers: Vec::new(),
            status_banner: "Ready".to_string(),
            next_job_id: 1,
            smoke_test: cfg.smoke_test,
            smoke_done: false,
        };
        if cfg.demo {
            seed_demo_workspace(&mut app, cfg.modal.as_deref(), cx);
        } else if !cfg.smoke_test {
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
                        pane.selection.clear();
                        pane.path_edit = None;
                        pane.rename = None;
                        pane.error = None;
                        pane.recompute_visible(app.settings.show_hidden, &app.filter_query);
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
        self.panes[pane_idx].toggle_sort(key, self.settings.show_hidden, &self.filter_query);
        cx.notify();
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
        let theme_icon = match self.settings.theme {
            ThemeMode::Dark => "icons/sun.svg",
            ThemeMode::Light => "icons/moon.svg",
        };
        let status_dot =
            if self.status_banner.starts_with("Error") || self.status_banner.contains("failed") {
                p.danger
            } else {
                p.success
            };
        let banner = if self.edit_watchers.is_empty() {
            self.status_banner.clone()
        } else {
            format!(
                "{} · {} editing",
                self.status_banner,
                self.edit_watchers.len()
            )
        };

        div()
            .id("fery-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .font_family(ui_font())
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.canvas)
            .text_color(p.text)
            .child(
                div()
                    .h(px(46.0))
                    .px_3()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .bg(p.header_bg)
                    .border_b_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .min_w_0()
                            .child(
                                div()
                                    .size(px(24.0))
                                    .rounded_md()
                                    .bg(p.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon("icons/logo.svg", 15.0, gpui::white())),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child("Fery"),
                            )
                            .child(div().w(px(1.0)).h(px(16.0)).bg(p.border_strong))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .min_w_0()
                                    .px_2()
                                    .py(px(3.0))
                                    .rounded_full()
                                    .bg(p.surface_hover)
                                    .child(
                                        div()
                                            .flex_none()
                                            .size(px(6.0))
                                            .rounded_full()
                                            .bg(status_dot),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(p.text_secondary)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(banner),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .id("tb-palette")
                                    .w(px(210.0))
                                    .h(px(28.0))
                                    .px_2()
                                    .rounded_md()
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .cursor_pointer()
                                    .hover(move |s| s.border_color(p.accent))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.palette_selected = 0;
                                        this.modal = ActiveModal::Palette;
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(icon("icons/search.svg", 13.0, p.text_muted))
                                            .child("Commands..."),
                                    )
                                    .child(kbd_pill("Ctrl+K", p)),
                            )
                            .child(ghost_btn(
                                "tb-sync",
                                "icons/sync.svg",
                                "Sync",
                                p,
                                cx.listener(|this, _, _, cx| this.open_sync_diff_modal(cx)),
                            ))
                            .child(ghost_btn(
                                "tb-ssh",
                                "icons/terminal.svg",
                                "SSH",
                                p,
                                cx.listener(|this, _, _, cx| this.open_ssh_modal(cx)),
                            ))
                            .child(div().w(px(1.0)).h(px(16.0)).bg(p.border_strong))
                            .child(icon_btn(
                                "tb-theme",
                                theme_icon,
                                p.text_secondary,
                                p,
                                cx.listener(|this, _, _, cx| this.toggle_theme(cx)),
                            ))
                            .child(icon_btn(
                                "tb-settings",
                                "icons/settings.svg",
                                p.text_secondary,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.modal = ActiveModal::Settings;
                                    cx.notify();
                                }),
                            ))
                            .child(icon_btn(
                                "tb-queue",
                                "icons/layers.svg",
                                if self.show_queue {
                                    p.accent_text
                                } else {
                                    p.text_secondary
                                },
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
