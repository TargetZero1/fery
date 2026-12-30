use crate::app::FeryApp;
use crate::edit_on_save::{EditEvent, start_edit_session};
use crate::preview::build_preview;
use crate::profile_modal::{ProfileDraft, ProfileField};
use crate::ssh_view::SshCmdState;
use crate::state::ActiveModal;
use crate::sync_view::{
    SyncDiffField, SyncDiffState, max_delete_exceeded, parse_exclude_patterns, parse_max_delete,
};
use fery_core::{KeychainStore, ProfileStore};
use fery_transfer::{SyncEngine, SyncOptions, SyncPlan};
use gpui::Context;
use std::sync::Arc;
use tokio::sync::mpsc;

impl FeryApp {
    pub fn preview_selected(&mut self, pane: usize, cx: &mut Context<Self>) {
        let Some(backend) = self.panes[pane].backend.clone() else {
            return;
        };
        let Some(entry) = self.panes[pane].selected_entry() else {
            return;
        };
        if entry.is_dir() {
            self.status_banner = "Select a file to preview".to_string();
            cx.notify();
            return;
        }
        let path = entry.path.clone();
        let name = entry.name.clone();
        self.status_banner = format!("Loading preview for {name}...");
        cx.notify();

        let (tx, mut rx) = mpsc::channel(1);
        self.bridge.spawn(async move {
            let res = backend
                .read_bytes(&path)
                .await
                .map(|bytes| build_preview(name, path, &bytes))
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Some(res) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    match res {
                        Ok(data) => {
                            app.status_banner = format!("Previewing {}", data.name);
                            app.modal = ActiveModal::Preview(data);
                        }
                        Err(e) => app.status_banner = format!("Preview failed: {e}"),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn edit_selected_on_save(&mut self, pane: usize, cx: &mut Context<Self>) {
        let Some(backend) = self.panes[pane].backend.clone() else {
            return;
        };
        let Some(entry) = self.panes[pane].selected_entry() else {
            return;
        };
        if entry.is_dir() {
            self.status_banner = "Select a file to edit".to_string();
            cx.notify();
            return;
        }
        let remote_path = entry.path.clone();
        let (done_tx, mut done_rx) = mpsc::channel(1);
        let (ev_tx, mut ev_rx) = mpsc::channel::<EditEvent>(16);
        let path_for_task = remote_path.clone();

        self.bridge.spawn(async move {
            let res = start_edit_session(backend, path_for_task, ev_tx)
                .await
                .map_err(|e| e.to_string());
            let _ = done_tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Some(res) = done_rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    match res {
                        Ok(handle) => {
                            app.status_banner =
                                format!("Editing {remote_path} (auto-upload on save)");
                            app.edit_watchers.push(handle);
                        }
                        Err(e) => app.status_banner = format!("Edit launch failed: {e}"),
                    }
                    cx.notify();
                });
            }
            while let Some(ev) = ev_rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    app.status_banner = ev.message;
                    if ev.ok {
                        app.refresh_pane(pane, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_new_profile_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = ActiveModal::NewProfile(ProfileDraft::default());
        cx.notify();
    }

    pub fn cycle_profile_protocol(&mut self, cx: &mut Context<Self>) {
        if let ActiveModal::NewProfile(draft) = &mut self.modal {
            draft.cycle_protocol();
            cx.notify();
        }
    }

    pub fn select_profile_field(&mut self, field: ProfileField, cx: &mut Context<Self>) {
        if let ActiveModal::NewProfile(draft) = &mut self.modal {
            draft.active_field = field;
            cx.notify();
        }
    }

    pub fn test_new_profile_connection(&mut self, cx: &mut Context<Self>) {
        let ActiveModal::NewProfile(draft) = &mut self.modal else {
            return;
        };
        if draft.testing {
            return;
        }
        let (profile, maybe_secret) = match draft.build_profile() {
            Ok(pair) => pair,
            Err(err) => {
                draft.error = Some(err.to_string());
                draft.test_message = None;
                draft.test_ok = None;
                cx.notify();
                return;
            }
        };
        draft.testing = true;
        draft.error = None;
        draft.test_ok = None;
        draft.test_message = Some("Testing connection...".to_string());
        cx.notify();

        let (tx, mut rx) = mpsc::channel(1);
        self.bridge.spawn(async move {
            let res = crate::connect::test_profile_connection(&profile, maybe_secret.as_deref())
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Some(res) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if let ActiveModal::NewProfile(d) = &mut app.modal {
                        d.testing = false;
                        match res {
                            Ok(count) => {
                                d.test_ok = Some(true);
                                d.test_message =
                                    Some(format!("Connected ({count} entries at root)"));
                                d.error = None;
                            }
                            Err(err) => {
                                d.test_ok = Some(false);
                                d.test_message = None;
                                d.error = Some(format!("Test failed: {err}"));
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn save_new_profile(&mut self, cx: &mut Context<Self>) {
        let ActiveModal::NewProfile(draft) = &mut self.modal else {
            return;
        };
        let (profile, maybe_secret) = match draft.build_profile() {
            Ok(pair) => pair,
            Err(err) => {
                draft.error = Some(err.to_string());
                cx.notify();
                return;
            }
        };
        if let Some(secret) = maybe_secret
            && let Err(err) =
                KeychainStore::set_secret(KeychainStore::default_service(), &profile.name, &secret)
        {
            draft.error = Some(err.to_string());
            cx.notify();
            return;
        }
        let saved_name = profile.name.clone();
        match ProfileStore::default_location().and_then(|store| {
            store.upsert_many(&[profile])?;
            store.load_all()
        }) {
            Ok(all) => {
                self.profiles = all;
                self.status_banner = format!("Saved profile '{saved_name}'");
                self.modal = ActiveModal::None;
            }
            Err(err) => {
                if let ActiveModal::NewProfile(d) = &mut self.modal {
                    d.error = Some(err.to_string());
                }
            }
        }
        cx.notify();
    }

    pub fn recompute_active_filter(&mut self, cx: &mut Context<Self>) {
        let filter = self.filter_query.clone();
        let show_hidden = self.settings.show_hidden;
        for pane in &mut self.panes {
            pane.recompute_visible(show_hidden, &filter);
        }
        cx.notify();
    }

    pub fn open_sync_diff_modal(&mut self, cx: &mut Context<Self>) {
        let src_pane = self.active_pane;
        let dst_pane = 1 - src_pane;
        let (Some(src_backend), Some(dst_backend)) = (
            self.panes[src_pane].backend.clone(),
            self.panes[dst_pane].backend.clone(),
        ) else {
            self.status_banner = "Connect both panes before running sync diff".to_string();
            cx.notify();
            return;
        };
        let state = SyncDiffState {
            src_pane,
            dst_pane,
            src_label: self.panes[src_pane].source.protocol_badge().to_string(),
            dst_label: self.panes[dst_pane].source.protocol_badge().to_string(),
            src_backend,
            dst_backend,
            delete_extra: true,
            verify_hash: self.settings.verify_blake3,
            exclude_draft: String::new(),
            max_delete_draft: String::new(),
            active_field: SyncDiffField::None,
            loading: true,
            plan: SyncPlan::default(),
            error: None,
        };
        self.modal = ActiveModal::SyncDiff(state);
        self.refresh_sync_diff(cx);
    }

    pub fn select_sync_field(&mut self, field: SyncDiffField, cx: &mut Context<Self>) {
        if let ActiveModal::SyncDiff(st) = &mut self.modal {
            st.active_field = field;
            cx.notify();
        }
    }

    pub fn rescan_sync_diff(&mut self, cx: &mut Context<Self>) {
        self.refresh_sync_diff(cx);
    }

    pub fn toggle_sync_delete_extra(&mut self, cx: &mut Context<Self>) {
        if let ActiveModal::SyncDiff(st) = &mut self.modal {
            st.delete_extra = !st.delete_extra;
            self.refresh_sync_diff(cx);
        }
    }

    pub(crate) fn refresh_sync_diff(&mut self, cx: &mut Context<Self>) {
        let ActiveModal::SyncDiff(st) = &mut self.modal else {
            return;
        };
        st.loading = true;
        st.error = None;
        let src = Arc::clone(&st.src_backend);
        let dst = Arc::clone(&st.dst_backend);
        let src_root = self.panes[st.src_pane].current_path.clone();
        let dst_root = self.panes[st.dst_pane].current_path.clone();
        let opts = SyncOptions {
            verify_hash: st.verify_hash,
            delete_extra: st.delete_extra,
            concurrency: self.settings.clamped_concurrency(),
            verify_integrity: self.settings.verify_blake3,
            max_bytes_per_sec: None,
            excludes: parse_exclude_patterns(&st.exclude_draft),
        };
        cx.notify();

        let (tx, mut rx) = mpsc::channel(1);
        self.bridge.spawn(async move {
            let res = SyncEngine::diff(src.as_ref(), &src_root, dst.as_ref(), &dst_root, &opts)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Some(res) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if let ActiveModal::SyncDiff(st) = &mut app.modal {
                        st.loading = false;
                        match res {
                            Ok(plan) => st.plan = plan,
                            Err(err) => st.error = Some(err),
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn apply_sync_diff(&mut self, cx: &mut Context<Self>) {
        let ActiveModal::SyncDiff(st) = self.modal.clone() else {
            return;
        };
        if let Err(msg) = parse_max_delete(&st.max_delete_draft) {
            self.status_banner = format!("Sync blocked: {msg}");
            cx.notify();
            return;
        }
        let (_, _, _, del) = st.plan.counts();
        if st.delete_extra
            && let Some((planned, limit)) = max_delete_exceeded(del, &st.max_delete_draft)
        {
            self.status_banner =
                format!("Sync blocked: {planned} planned delete(s) exceed max delete ({limit})");
            cx.notify();
            return;
        }
        let opts = SyncOptions {
            verify_hash: st.verify_hash,
            delete_extra: st.delete_extra,
            concurrency: self.settings.clamped_concurrency(),
            verify_integrity: self.settings.verify_blake3,
            max_bytes_per_sec: self.settings.bandwidth_limit_bytes_per_sec(),
            excludes: parse_exclude_patterns(&st.exclude_draft),
        };
        self.modal = ActiveModal::None;
        self.status_banner = "Applying sync diff...".to_string();
        cx.notify();

        let (tx, mut rx) = mpsc::channel(1);
        let dst_pane = st.dst_pane;
        self.bridge.spawn(async move {
            let res = SyncEngine::apply(st.src_backend, st.dst_backend, &st.plan, opts, None, None)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Some(res) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    match res {
                        Ok(summary) => {
                            app.status_banner = format!(
                                "Sync done: {} file(s) ({:.2} MiB/s)",
                                summary.files_transferred,
                                summary.throughput_mib_per_sec()
                            );
                            app.refresh_pane(dst_pane, cx);
                        }
                        Err(e) => app.status_banner = format!("Sync failed: {e}"),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_ssh_modal(&mut self, cx: &mut Context<Self>) {
        let pane = self.active_pane;
        self.modal = ActiveModal::SshCmd(SshCmdState {
            pane,
            host_label: self.panes[pane].source.display_label(),
            draft: String::new(),
            running: false,
            log: Vec::new(),
        });
        cx.notify();
    }

    pub fn run_ssh_command(&mut self, cx: &mut Context<Self>) {
        let ActiveModal::SshCmd(st) = &mut self.modal else {
            return;
        };
        let cmd = st.draft.trim().to_string();
        if cmd.is_empty() || st.running {
            return;
        }
        let Some(backend) = self.panes[st.pane].backend.clone() else {
            st.log.push("Pane is not connected.".to_string());
            cx.notify();
            return;
        };
        st.running = true;
        st.log.push(format!("$ {cmd}"));
        st.draft.clear();
        cx.notify();

        let (tx, mut rx) = mpsc::channel(1);
        self.bridge.spawn(async move {
            let res = backend.exec_command(&cmd).await.map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Some(res) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if let ActiveModal::SshCmd(st) = &mut app.modal {
                        st.running = false;
                        match res {
                            Ok(output) => {
                                for line in output.lines().take(200) {
                                    st.log.push(line.to_string());
                                }
                            }
                            Err(e) => st.log.push(format!("error: {e}")),
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}
