use crate::app::FeryApp;
use crate::edit_on_save::{EditEvent, start_edit_session};
use crate::preview::build_preview;
use crate::profile_modal::{ProfileDraft, ProfileField};
use crate::state::ActiveModal;
use fery_core::{KeychainStore, ProfileStore};
use gpui::Context;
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
}
