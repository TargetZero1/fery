use crate::app::FeryApp;
use crate::connect::scan_local_configs;
use crate::state::{ActiveModal, JobStatus, PaletteAction, QueueItem};
use fery_core::{FeryError, ProfileStore, StorageBackend, TransferProgress, TransferSummary};
use fery_transfer::{TransferControl, TransferEngine, TransferOptions};
use gpui::Context;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc;

impl FeryApp {
    pub fn copy_selected_between(
        &mut self,
        src_pane: usize,
        dst_pane: usize,
        cx: &mut Context<Self>,
    ) {
        let items: Vec<(String, String)> = self.panes[src_pane]
            .selected_entries()
            .into_iter()
            .map(|e| (e.path.clone(), e.name.clone()))
            .collect();
        self.enqueue_copy_batch(src_pane, dst_pane, items, cx);
    }

    pub fn enqueue_copy_batch(
        &mut self,
        src_pane: usize,
        dst_pane: usize,
        items: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        if self.panes[src_pane].backend.is_none() || self.panes[dst_pane].backend.is_none() {
            self.status_banner = "Connect both panes before transferring".to_string();
            cx.notify();
            return;
        }
        let count = items.len();
        for (path, name) in items {
            self.enqueue_copy(src_pane, dst_pane, path, name, cx);
        }
        if count > 1 {
            self.status_banner = format!("Queued {count} items for transfer");
            cx.notify();
        }
    }

    pub fn enqueue_copy(
        &mut self,
        src_pane: usize,
        dst_pane: usize,
        src_path: String,
        label: String,
        cx: &mut Context<Self>,
    ) {
        let (Some(src_backend), Some(dst_backend)) = (
            self.panes[src_pane].backend.clone(),
            self.panes[dst_pane].backend.clone(),
        ) else {
            self.status_banner = "Connect both panes before transferring".to_string();
            cx.notify();
            return;
        };
        let dst_path = self.panes[dst_pane].current_path.clone();
        let verify = self.settings.verify_blake3;
        let concurrency = self.settings.clamped_concurrency();
        let id = self.next_job_id;
        self.next_job_id += 1;
        let now = Instant::now();
        let control = TransferControl::new();

        self.queue.push(QueueItem {
            id,
            label,
            src_path: src_path.clone(),
            dst_path: dst_path.clone(),
            src_backend: Arc::clone(&src_backend),
            dst_backend: Arc::clone(&dst_backend),
            dst_pane,
            verify,
            concurrency,
            status: JobStatus::Running,
            files_done: 0,
            files_total: 0,
            bytes_done: 0,
            bytes_total: 0,
            control: control.clone(),
            last_bytes: 0,
            last_tick: now,
            rate_mib_s: 0.0,
        });
        self.show_queue = true;
        cx.notify();

        self.launch_transfer(
            id,
            src_backend,
            src_path,
            dst_backend,
            dst_path,
            verify,
            concurrency,
            control,
            cx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn launch_transfer(
        &mut self,
        id: u64,
        src: Arc<dyn StorageBackend>,
        src_path: String,
        dst: Arc<dyn StorageBackend>,
        dst_path: String,
        verify: bool,
        concurrency: usize,
        control: TransferControl,
        cx: &mut Context<Self>,
    ) {
        enum Event {
            Progress(TransferProgress),
            Finished(Result<TransferSummary, FeryError>),
        }
        let (ev_tx, mut ev_rx) = mpsc::channel::<Event>(64);
        let (prog_tx, mut prog_rx) = mpsc::channel::<TransferProgress>(64);

        let ev_tx_prog = ev_tx.clone();
        self.bridge.spawn(async move {
            while let Some(p) = prog_rx.recv().await {
                let _ = ev_tx_prog.send(Event::Progress(p)).await;
            }
        });

        self.bridge.spawn(async move {
            let res = TransferEngine::copy_tree_with_control(
                src,
                &src_path,
                dst,
                &dst_path,
                TransferOptions {
                    concurrency,
                    verify_integrity: verify,
                    ..TransferOptions::default()
                },
                Some(prog_tx),
                Some(control),
            )
            .await;
            let _ = ev_tx.send(Event::Finished(res)).await;
        });

        cx.spawn(async move |this, cx| {
            while let Some(event) = ev_rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    let Some(job) = app.queue.iter_mut().find(|j| j.id == id) else {
                        return;
                    };
                    match event {
                        Event::Progress(p) => {
                            let now = Instant::now();
                            let dt = now.duration_since(job.last_tick).as_secs_f64();
                            if dt >= 0.08 {
                                let delta = p.bytes_done.saturating_sub(job.last_bytes);
                                let rate = (delta as f64 / (1024.0 * 1024.0)) / dt;
                                job.rate_mib_s = rate;
                                job.last_bytes = p.bytes_done;
                                job.last_tick = now;
                                app.throughput.push(rate);
                            }
                            job.files_total = p.files_total;
                            job.files_done = p.files_done;
                            job.bytes_total = p.bytes_total;
                            job.bytes_done = p.bytes_done;
                        }
                        Event::Finished(Ok(summary)) => {
                            job.status = JobStatus::Done;
                            job.files_done = summary.files_transferred;
                            job.files_total = summary.files_transferred;
                            job.bytes_done = summary.bytes_transferred;
                            job.bytes_total = summary.bytes_transferred;
                            let rate = summary.throughput_mib_per_sec();
                            app.history.record_outcome(
                                job.label.clone(),
                                &job.status,
                                summary.files_transferred,
                                summary.bytes_transferred,
                                rate,
                                summary.verified,
                            );
                            let _ = app.history.save_default();
                            app.throughput.push(rate);
                            app.status_banner = format!(
                                "Transferred {} file(s) at {rate:.2} MiB/s",
                                summary.files_transferred
                            );
                            let dst_pane = job.dst_pane;
                            app.refresh_pane(dst_pane, cx);
                        }
                        Event::Finished(Err(FeryError::Cancelled)) => {
                            job.status = JobStatus::Cancelled;
                            app.history.record_outcome(
                                job.label.clone(),
                                &job.status,
                                job.files_done,
                                job.bytes_done,
                                0.0,
                                job.verify,
                            );
                            let _ = app.history.save_default();
                            app.status_banner = "Transfer cancelled".to_string();
                        }
                        Event::Finished(Err(e)) => {
                            job.status = JobStatus::Failed(e.to_string());
                            app.history.record_outcome(
                                job.label.clone(),
                                &job.status,
                                job.files_done,
                                job.bytes_done,
                                0.0,
                                job.verify,
                            );
                            let _ = app.history.save_default();
                            app.status_banner = format!("Transfer failed: {e}");
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn pause_job(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(j) = self.queue.iter_mut().find(|j| j.id == id) {
            j.control.pause();
            j.status = JobStatus::Paused;
            cx.notify();
        }
    }

    pub fn resume_job(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(j) = self.queue.iter_mut().find(|j| j.id == id) {
            j.control.resume();
            j.status = JobStatus::Running;
            cx.notify();
        }
    }

    pub fn cancel_job(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(j) = self.queue.iter_mut().find(|j| j.id == id) {
            j.control.cancel();
            j.status = JobStatus::Cancelled;
            cx.notify();
        }
    }

    pub fn retry_job(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(old) = self.queue.iter_mut().find(|j| j.id == id) else {
            return;
        };
        let control = TransferControl::new();
        old.control = control.clone();
        old.status = JobStatus::Running;
        old.files_done = 0;
        old.bytes_done = 0;
        old.last_bytes = 0;
        old.last_tick = Instant::now();
        let (src, sp, dst, dp, verify, conc) = (
            Arc::clone(&old.src_backend),
            old.src_path.clone(),
            Arc::clone(&old.dst_backend),
            old.dst_path.clone(),
            old.verify,
            old.concurrency,
        );
        cx.notify();
        self.launch_transfer(id, src, sp, dst, dp, verify, conc, control, cx);
    }

    pub fn clear_finished_jobs(&mut self, cx: &mut Context<Self>) {
        self.queue
            .retain(|j| matches!(j.status, JobStatus::Running | JobStatus::Paused));
        cx.notify();
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        let _ = self.history.save_default();
        cx.notify();
    }

    pub fn open_importer_modal(&mut self, cx: &mut Context<Self>) {
        let res = scan_local_configs();
        self.modal = ActiveModal::Importer(res);
        cx.notify();
    }

    pub fn apply_discovered_imports(&mut self, cx: &mut Context<Self>) {
        let ActiveModal::Importer(res) = &self.modal else {
            return;
        };
        let incoming = res.profiles.clone();
        match ProfileStore::default_location().and_then(|store| {
            store.upsert_many(&incoming)?;
            store.load_all()
        }) {
            Ok(all) => {
                self.profiles = all;
                self.status_banner = format!("Saved {} profile(s)", incoming.len());
                self.modal = ActiveModal::None;
            }
            Err(e) => self.status_banner = format!("Save failed: {e}"),
        }
        cx.notify();
    }

    pub fn remove_profile(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Ok(store) = ProfileStore::default_location() {
            let _ = store.remove(name);
            self.profiles = store.load_all().unwrap_or_default();
            cx.notify();
        }
    }

    pub fn open_new_folder_modal(&mut self, pane: usize, cx: &mut Context<Self>) {
        self.modal = ActiveModal::NewFolder {
            pane,
            draft: String::new(),
        };
        cx.notify();
    }

    pub fn confirm_new_folder(&mut self, pane: usize, raw_name: String, cx: &mut Context<Self>) {
        let name = if raw_name.trim().is_empty() {
            "new-folder".to_string()
        } else {
            raw_name.trim().to_string()
        };
        let Some(backend) = self.panes[pane].backend.clone() else {
            return;
        };
        let base = self.panes[pane].current_path.trim_matches('/');
        let target = if base.is_empty() {
            name
        } else {
            format!("{base}/{name}")
        };
        self.modal = ActiveModal::None;
        let (tx, mut rx) = mpsc::channel(1);
        self.bridge.spawn(async move {
            let _ = tx
                .send(backend.mkdir(&target).await.map_err(|e| e.to_string()))
                .await;
        });
        cx.spawn(async move |this, cx| {
            if let Some(res) = rx.recv().await {
                let _ = this.update(cx, |app, cx| match res {
                    Ok(()) => app.refresh_pane(pane, cx),
                    Err(e) => {
                        app.panes[pane].error = Some(e);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn request_delete_selected(&mut self, pane: usize, cx: &mut Context<Self>) {
        let targets: Vec<crate::selection::DeleteTarget> = self.panes[pane]
            .selected_entries()
            .into_iter()
            .map(|e| crate::selection::DeleteTarget {
                path: e.path.clone(),
                name: e.name.clone(),
                is_dir: e.is_dir(),
                size: e.size,
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        if self.settings.confirm_delete {
            self.modal = ActiveModal::ConfirmDelete { pane, targets };
            cx.notify();
        } else {
            self.execute_delete_batch(pane, targets, cx);
        }
    }

    pub fn execute_delete_batch(
        &mut self,
        pane: usize,
        targets: Vec<crate::selection::DeleteTarget>,
        cx: &mut Context<Self>,
    ) {
        let Some(backend) = self.panes[pane].backend.clone() else {
            return;
        };
        self.modal = ActiveModal::None;
        let (tx, mut rx) = mpsc::channel(1);
        self.bridge.spawn(async move {
            let mut deleted = 0usize;
            let mut first_err: Option<String> = None;
            for target in targets {
                match backend.delete(&target.path).await {
                    Ok(()) => deleted += 1,
                    Err(e) if first_err.is_none() => first_err = Some(e.to_string()),
                    Err(_) => {}
                }
            }
            let _ = tx.send((deleted, first_err)).await;
        });
        cx.spawn(async move |this, cx| {
            if let Some((deleted, first_err)) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if let Some(err) = first_err {
                        app.panes[pane].error = Some(err.clone());
                        app.status_banner = format!("Deleted {deleted} item(s); error: {err}");
                    } else {
                        app.status_banner = format!("Deleted {deleted} item(s)");
                    }
                    app.refresh_pane(pane, cx);
                });
            }
        })
        .detach();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.settings.theme = self.settings.theme.toggle();
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn toggle_verify(&mut self, cx: &mut Context<Self>) {
        self.settings.verify_blake3 = !self.settings.verify_blake3;
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn toggle_confirm_delete(&mut self, cx: &mut Context<Self>) {
        self.settings.confirm_delete = !self.settings.confirm_delete;
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn toggle_show_hidden(&mut self, cx: &mut Context<Self>) {
        self.settings.show_hidden = !self.settings.show_hidden;
        let _ = self.settings.save_default();
        self.recompute_active_filter(cx);
    }

    pub fn adjust_concurrency(&mut self, delta: isize, cx: &mut Context<Self>) {
        let next = (self.settings.concurrency as isize + delta).clamp(1, 64) as usize;
        self.settings.concurrency = next;
        let _ = self.settings.save_default();
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = ActiveModal::None;
        cx.notify();
    }

    pub fn run_palette_action(&mut self, action: PaletteAction, cx: &mut Context<Self>) {
        self.modal = ActiveModal::None;
        match action {
            PaletteAction::CopySelection => {
                self.copy_selected_between(self.active_pane, 1 - self.active_pane, cx);
            }
            PaletteAction::PreviewSelected => self.preview_selected(self.active_pane, cx),
            PaletteAction::EditSelected => self.edit_selected_on_save(self.active_pane, cx),
            PaletteAction::SyncDiff => self.open_sync_diff_modal(cx),
            PaletteAction::SshCommand => self.open_ssh_modal(cx),
            PaletteAction::NewProfile => self.open_new_profile_modal(cx),
            PaletteAction::RefreshActive => self.refresh_pane(self.active_pane, cx),
            PaletteAction::ToggleTheme => self.toggle_theme(cx),
            PaletteAction::OpenImporter => self.open_importer_modal(cx),
            PaletteAction::OpenSettings => {
                self.modal = ActiveModal::Settings;
                cx.notify();
            }
            PaletteAction::NewFolder => self.open_new_folder_modal(self.active_pane, cx),
            PaletteAction::ToggleQueue => {
                self.show_queue = !self.show_queue;
                cx.notify();
            }
            PaletteAction::JumpPath => self.open_path_jump(self.active_pane, cx),
            PaletteAction::RenameSelected => self.start_inline_rename(self.active_pane, cx),
        }
    }
}
