//! Multi-selection state and batch delete summary helpers for desktop panes.

use crate::state::format_size;
use gpui::{Context, Half, Pixels, Point, SharedString, Window, div, prelude::*, px, rgb};
use std::collections::BTreeSet;

/// Tracks focus, range anchor, and selected visible row indices for one pane.
#[derive(Debug, Clone, Default)]
pub struct SelectionState {
    focus: Option<usize>,
    anchor: Option<usize>,
    selected: BTreeSet<usize>,
}

impl SelectionState {
    pub fn click(&mut self, ix: usize, ctrl: bool, shift: bool, len: usize) {
        if len == 0 {
            self.clear();
            return;
        }
        let target = ix.min(len - 1);
        if shift {
            let anchor = self.anchor.or(self.focus).unwrap_or(target).min(len - 1);
            let (lo, hi) = (anchor.min(target), anchor.max(target));
            self.selected.clear();
            self.selected.extend(lo..=hi);
            self.focus = Some(target);
            self.anchor = Some(anchor);
        } else if ctrl {
            if !self.selected.insert(target) {
                self.selected.remove(&target);
            }
            self.focus = Some(target);
            self.anchor = Some(target);
        } else {
            self.selected.clear();
            self.selected.insert(target);
            self.focus = Some(target);
            self.anchor = Some(target);
        }
    }

    pub fn select_all(&mut self, len: usize) {
        self.selected.clear();
        if len == 0 {
            self.focus = None;
            self.anchor = None;
            return;
        }
        self.selected.extend(0..len);
        self.focus = self.focus.map(|f| f.min(len - 1)).or(Some(0));
        self.anchor = Some(0);
    }

    pub fn move_focus(&mut self, next: usize, extend: bool, len: usize) {
        if len == 0 {
            self.clear();
            return;
        }
        let target = next.min(len - 1);
        if extend {
            let anchor = self.anchor.or(self.focus).unwrap_or(target).min(len - 1);
            let (lo, hi) = (anchor.min(target), anchor.max(target));
            self.selected.clear();
            self.selected.extend(lo..=hi);
            self.focus = Some(target);
            self.anchor = Some(anchor);
        } else {
            self.selected.clear();
            self.selected.insert(target);
            self.focus = Some(target);
            self.anchor = Some(target);
        }
    }

    pub fn clear_to_focus(&mut self) {
        if let Some(f) = self.focus {
            self.selected.clear();
            self.selected.insert(f);
            self.anchor = Some(f);
        } else {
            self.selected.clear();
            self.anchor = None;
        }
    }

    pub fn clear(&mut self) {
        self.selected.clear();
        self.focus = None;
        self.anchor = None;
    }

    pub fn sync_after_recompute(&mut self, len: usize) {
        if len == 0 {
            self.clear();
            return;
        }
        self.selected.retain(|&ix| ix < len);
        self.focus = self.focus.map(|f| f.min(len - 1));
        self.anchor = self.anchor.map(|a| a.min(len - 1));
        if self.selected.is_empty() {
            let next = self.focus.unwrap_or(0);
            self.selected.insert(next);
            self.focus = Some(next);
            self.anchor = Some(next);
        } else if self.focus.is_none() {
            self.focus = self.selected.iter().next().copied();
        }
    }

    pub fn is_selected(&self, ix: usize) -> bool {
        self.selected.contains(&ix)
    }

    pub fn focus(&self) -> Option<usize> {
        self.focus
    }

    pub fn len(&self) -> usize {
        self.selected.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.selected.is_empty()
    }

    pub fn indices(&self) -> Vec<usize> {
        self.selected.iter().copied().collect()
    }
}

/// Drag payload supporting single or multi-selected items across panes.
#[derive(Clone)]
pub struct DragEntry {
    pub source_pane: usize,
    pub items: Vec<(String, String)>,
    pub position: Point<Pixels>,
}

impl DragEntry {
    pub fn single(source_pane: usize, name: impl Into<String>, path: String) -> Self {
        Self {
            source_pane,
            items: vec![(path, name.into())],
            position: Point::default(),
        }
    }

    pub fn batch(source_pane: usize, items: Vec<(String, String)>) -> Self {
        Self {
            source_pane,
            items,
            position: Point::default(),
        }
    }

    pub fn at_position(mut self, pos: Point<Pixels>) -> Self {
        self.position = pos;
        self
    }

    fn label(&self) -> SharedString {
        if self.items.len() == 1 {
            format!("Copy {}", self.items[0].1).into()
        } else {
            format!("Copy {} items", self.items.len()).into()
        }
    }
}

impl Render for DragEntry {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let w = px(200.0);
        let h = px(32.0);
        div()
            .pl(self.position.x - w.half())
            .pt(self.position.y - h.half())
            .child(
                div()
                    .w(w)
                    .h(h)
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded_md()
                    .bg(rgb(0x1d4ed8))
                    .border_1()
                    .border_color(rgb(0x60a5fa))
                    .text_xs()
                    .text_color(rgb(0xffffff))
                    .shadow_md()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(self.label()),
            )
    }
}

/// Snapshot of a file or folder queued for deletion confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteTarget {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Copy rendered inside the delete confirmation modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteSummary {
    pub headline: String,
    pub preview_names: Vec<String>,
    pub overflow_count: usize,
}

const MAX_PREVIEW_NAMES: usize = 5;

pub fn summarize_delete(targets: &[DeleteTarget]) -> DeleteSummary {
    if targets.len() == 1 {
        let t = &targets[0];
        let headline = if t.is_dir {
            format!(
                "Permanently remove folder '{}'? This cannot be undone.",
                t.name
            )
        } else {
            format!(
                "Permanently remove '{}' ({})? This cannot be undone.",
                t.name,
                format_size(t.size, false)
            )
        };
        return DeleteSummary {
            headline,
            preview_names: vec![t.name.clone()],
            overflow_count: 0,
        };
    }

    let files = targets.iter().filter(|t| !t.is_dir).count();
    let dirs = targets.iter().filter(|t| t.is_dir).count();
    let total_bytes: u64 = targets.iter().filter(|t| !t.is_dir).map(|t| t.size).sum();

    let count_phrase = match (files, dirs) {
        (f, 0) => format!("{f} {}", if f == 1 { "file" } else { "files" }),
        (0, d) => format!("{d} {}", if d == 1 { "folder" } else { "folders" }),
        (f, d) => format!(
            "{f} {} and {d} {}",
            if f == 1 { "file" } else { "files" },
            if d == 1 { "folder" } else { "folders" }
        ),
    };
    let headline = if files > 0 {
        format!(
            "Permanently remove {count_phrase} ({})? This cannot be undone.",
            format_size(total_bytes, false)
        )
    } else {
        format!("Permanently remove {count_phrase}? This cannot be undone.")
    };

    let preview_names = targets
        .iter()
        .take(MAX_PREVIEW_NAMES)
        .map(|t| t.name.clone())
        .collect();
    let overflow_count = targets.len().saturating_sub(MAX_PREVIEW_NAMES);
    DeleteSummary {
        headline,
        preview_names,
        overflow_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(name: &str, is_dir: bool, size: u64) -> DeleteTarget {
        DeleteTarget {
            path: name.to_string(),
            name: name.to_string(),
            is_dir,
            size,
        }
    }

    #[test]
    fn click_ctrl_and_shift_selection_follow_desktop_semantics() {
        let mut sel = SelectionState::default();
        sel.click(1, false, false, 6);
        assert_eq!(sel.indices(), vec![1]);
        assert_eq!(sel.focus(), Some(1));

        // Ctrl+Click adds without clearing.
        sel.click(4, true, false, 6);
        assert_eq!(sel.indices(), vec![1, 4]);
        assert_eq!(sel.focus(), Some(4));

        // Ctrl+Click on an already selected row toggles it off.
        sel.click(1, true, false, 6);
        assert_eq!(sel.indices(), vec![4]);

        // Shift+Click builds a contiguous range from anchor (1) to target (3).
        sel.click(3, false, true, 6);
        assert_eq!(sel.indices(), vec![1, 2, 3]);
        // Anchor stays pinned at 1 so a second Shift+Click expands/shrinks cleanly.
        sel.click(2, false, true, 6);
        assert_eq!(sel.indices(), vec![1, 2]);
        assert_eq!(sel.focus(), Some(2));
    }

    #[test]
    fn select_all_move_focus_clear_and_recompute() {
        let mut sel = SelectionState::default();
        sel.select_all(4);
        assert_eq!(sel.indices(), vec![0, 1, 2, 3]);

        sel.clear_to_focus();
        assert_eq!(sel.indices(), vec![0]);

        sel.move_focus(2, true, 4);
        assert_eq!(sel.indices(), vec![0, 1, 2]);
        assert_eq!(sel.focus(), Some(2));

        sel.sync_after_recompute(2);
        assert_eq!(sel.indices(), vec![0, 1]);
        assert_eq!(sel.focus(), Some(1));

        sel.sync_after_recompute(0);
        assert!(sel.is_empty());
        assert_eq!(sel.focus(), None);
    }

    #[test]
    fn summarize_delete_formats_single_and_batch_counts() {
        let single_file = summarize_delete(&[target("a.txt", false, 2048)]);
        assert!(single_file.headline.contains("'a.txt' (2.0 KiB)"));
        assert_eq!(single_file.overflow_count, 0);

        let single_dir = summarize_delete(&[target("logs", true, 0)]);
        assert!(single_dir.headline.contains("folder 'logs'"));

        let batch = vec![
            target("f1", false, 1024),
            target("f2", false, 1024),
            target("f3", false, 1024),
            target("d1", true, 0),
            target("f4", false, 1024),
            target("f5", false, 1024),
        ];
        let summary = summarize_delete(&batch);
        assert!(summary.headline.contains("5 files and 1 folder (5.0 KiB)"));
        assert_eq!(summary.preview_names.len(), 5);
        assert_eq!(summary.overflow_count, 1);
    }
}
