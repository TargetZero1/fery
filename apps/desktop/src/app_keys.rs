use crate::app::FeryApp;
use crate::state::{ActiveModal, palette_items};
use crate::sync_view::SyncDiffField;
use gpui::{Context, KeyDownEvent, ScrollStrategy, Window};

impl FeryApp {
    pub(crate) fn on_key_down(
        &mut self,
        ev: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
        let shift = ev.keystroke.modifiers.shift;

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

        if let ActiveModal::NewProfile(draft) = &mut self.modal {
            match key {
                "escape" => self.modal = ActiveModal::None,
                "enter" => {
                    self.save_new_profile(cx);
                    return;
                }
                "backspace" => {
                    draft.active_text_mut().pop();
                }
                k if k.len() == 1 && !ctrl => draft.active_text_mut().push_str(k),
                _ => {}
            }
            cx.notify();
            return;
        }

        if let ActiveModal::SyncDiff(st) = &mut self.modal {
            match key {
                "escape" => self.modal = ActiveModal::None,
                "tab" => {
                    st.active_field = match st.active_field {
                        SyncDiffField::Excludes => SyncDiffField::MaxDelete,
                        _ => SyncDiffField::Excludes,
                    };
                }
                "enter" if st.active_field != SyncDiffField::None => {
                    self.refresh_sync_diff(cx);
                    return;
                }
                "backspace" => match st.active_field {
                    SyncDiffField::Excludes => {
                        st.exclude_draft.pop();
                    }
                    SyncDiffField::MaxDelete => {
                        st.max_delete_draft.pop();
                    }
                    SyncDiffField::None => {}
                },
                "space" if st.active_field == SyncDiffField::Excludes => {
                    st.exclude_draft.push(' ');
                }
                k if k.len() == 1 && !ctrl => match st.active_field {
                    SyncDiffField::Excludes => st.exclude_draft.push_str(k),
                    SyncDiffField::MaxDelete if k.chars().all(|c| c.is_ascii_digit()) => {
                        st.max_delete_draft.push_str(k);
                    }
                    _ => {}
                },
                _ => {}
            }
            cx.notify();
            return;
        }

        if let ActiveModal::SshCmd(state) = &mut self.modal {
            match key {
                "escape" => self.modal = ActiveModal::None,
                "enter" => {
                    self.run_ssh_command(cx);
                    return;
                }
                "backspace" => {
                    state.draft.pop();
                }
                k if k.len() == 1 && !ctrl => state.draft.push_str(k),
                "space" => state.draft.push(' '),
                _ => {}
            }
            cx.notify();
            return;
        }

        if matches!(self.modal, ActiveModal::Palette) {
            let count = palette_items().len();
            match key {
                "escape" => self.close_modal(cx),
                "up" => {
                    self.palette_selected = self.palette_selected.saturating_sub(1);
                    cx.notify();
                }
                "down" => {
                    self.palette_selected = (self.palette_selected + 1).min(count - 1);
                    cx.notify();
                }
                "enter" => {
                    let (_, _, act) = palette_items()[self.palette_selected];
                    self.run_palette_action(act, cx);
                }
                _ => {}
            }
            return;
        }

        if key == "escape" {
            if self.filter_active || !self.filter_query.is_empty() {
                self.filter_active = false;
                self.filter_query.clear();
                self.recompute_active_filter(cx);
            } else if matches!(self.modal, ActiveModal::None)
                && self.panes[self.active_pane].selection.len() > 1
            {
                self.panes[self.active_pane].selection.clear_to_focus();
                cx.notify();
            } else {
                self.close_modal(cx);
            }
            return;
        }

        if ctrl && shift && key == "t" {
            self.open_ssh_modal(cx);
            return;
        }
        if ctrl && key == "d" {
            self.open_sync_diff_modal(cx);
            return;
        }
        if ctrl && key == "k" {
            self.palette_selected = 0;
            self.modal = ActiveModal::Palette;
            cx.notify();
            return;
        }
        if ctrl && key == "n" {
            self.open_new_profile_modal(cx);
            return;
        }
        if ctrl && key == "f" {
            self.filter_active = true;
            cx.notify();
            return;
        }
        if ctrl && key == "e" {
            self.edit_selected_on_save(self.active_pane, cx);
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

        if self.filter_active {
            match key {
                "enter" => {
                    self.filter_active = false;
                    cx.notify();
                }
                "backspace" => {
                    self.filter_query.pop();
                    self.recompute_active_filter(cx);
                }
                k if k.len() == 1 && !ctrl => {
                    self.filter_query.push_str(k);
                    self.recompute_active_filter(cx);
                }
                _ => {}
            }
            return;
        }

        if let Some(rename) = &mut self.panes[self.active_pane].rename {
            match key {
                "escape" => self.panes[self.active_pane].rename = None,
                "enter" => {
                    self.commit_inline_rename(self.active_pane, cx);
                    return;
                }
                "backspace" => {
                    rename.draft.pop();
                }
                "space" => rename.draft.push(' '),
                k if k.len() == 1 && !ctrl => rename.draft.push_str(k),
                _ => {}
            }
            cx.notify();
            return;
        }

        if let Some(draft) = &mut self.panes[self.active_pane].path_edit {
            match key {
                "escape" => self.panes[self.active_pane].path_edit = None,
                "enter" => {
                    self.commit_path_jump(self.active_pane, cx);
                    return;
                }
                "backspace" => {
                    draft.pop();
                }
                "space" => draft.push(' '),
                k if k.len() == 1 && !ctrl => draft.push_str(k),
                _ => {}
            }
            cx.notify();
            return;
        }

        if ctrl && key == "l" && matches!(self.modal, ActiveModal::None) {
            self.open_path_jump(self.active_pane, cx);
            return;
        }
        if ctrl && key == "a" && matches!(self.modal, ActiveModal::None) && !self.filter_active {
            let len = self.panes[self.active_pane].visible.len();
            self.panes[self.active_pane].selection.select_all(len);
            cx.notify();
            return;
        }
        match key {
            "/" => {
                self.filter_active = true;
                cx.notify();
            }
            "space" => self.preview_selected(self.active_pane, cx),
            "tab" => {
                self.active_pane = 1 - self.active_pane;
                cx.notify();
            }
            "up" => {
                let p = &mut self.panes[self.active_pane];
                let len = p.visible.len();
                if let Some(ix) = p.selection.focus() {
                    let next = ix.saturating_sub(1);
                    p.selection.move_focus(next, shift, len);
                    p.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
                    cx.notify();
                }
            }
            "down" => {
                let p = &mut self.panes[self.active_pane];
                let len = p.visible.len();
                if len > 0 {
                    let next = p
                        .selection
                        .focus()
                        .map(|ix| (ix + 1).min(len - 1))
                        .unwrap_or(0);
                    p.selection.move_focus(next, shift, len);
                    p.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
                    cx.notify();
                }
            }
            "enter" => {
                let entry_info = self.panes[self.active_pane]
                    .selected_entry()
                    .map(|e| (e.is_dir(), e.path.clone()));
                match entry_info {
                    Some((true, dir)) => self.navigate_pane(self.active_pane, dir, cx),
                    Some((false, _)) => self.preview_selected(self.active_pane, cx),
                    None => {}
                }
            }
            "f2" => self.start_inline_rename(self.active_pane, cx),
            "delete" => self.request_delete_selected(self.active_pane, cx),
            "backspace" => self.go_up(self.active_pane, cx),
            "f5" => self.copy_selected_between(self.active_pane, 1 - self.active_pane, cx),
            "f6" => self.refresh_pane(self.active_pane, cx),
            _ => {}
        }
    }
}
