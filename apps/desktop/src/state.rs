use crate::connect::PaneSource;
use crate::preview::PreviewData;
use crate::profile_modal::ProfileDraft;
use crate::ssh_view::SshCmdState;
use crate::sync_view::SyncDiffState;
use fery_core::{Entry, StorageBackend};
use fery_import::ImportResult;
use fery_transfer::TransferControl;
use gpui::{
    Context, Half, Pixels, Point, SharedString, UniformListScrollHandle, Window, div, prelude::*,
    px, rgb,
};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

pub const SPARKLINE_SAMPLES: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Size,
    Modified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Asc,
    Desc,
}

impl SortOrder {
    pub fn flip(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

pub struct PaneState {
    pub source: PaneSource,
    pub backend: Option<Arc<dyn StorageBackend>>,
    pub current_path: String,
    pub entries: Vec<Entry>,
    pub visible: Vec<usize>,
    pub selected: Option<usize>,
    pub sort_key: SortKey,
    pub sort_order: SortOrder,
    pub loading: bool,
    pub error: Option<String>,
    pub scroll: UniformListScrollHandle,
}

impl PaneState {
    pub fn new(source: PaneSource) -> Self {
        Self {
            source,
            backend: None,
            current_path: String::new(),
            entries: Vec::new(),
            visible: Vec::new(),
            selected: None,
            sort_key: SortKey::Name,
            sort_order: SortOrder::Asc,
            loading: false,
            error: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn recompute_visible(&mut self, show_hidden: bool, filter: &str) {
        self.visible = visible_indices(
            &self.entries,
            self.sort_key,
            self.sort_order,
            show_hidden,
            filter,
        );
        self.selected = match (self.selected, self.visible.len()) {
            (_, 0) => None,
            (Some(ix), len) => Some(ix.min(len - 1)),
            (None, _) => Some(0),
        };
    }

    pub fn selected_entry(&self) -> Option<&Entry> {
        let vis_ix = self.selected?;
        let entry_ix = *self.visible.get(vis_ix)?;
        self.entries.get(entry_ix)
    }

    pub fn toggle_sort(&mut self, key: SortKey, show_hidden: bool, filter: &str) {
        if self.sort_key == key {
            self.sort_order = self.sort_order.flip();
        } else {
            self.sort_key = key;
            self.sort_order = SortOrder::Asc;
        }
        self.recompute_visible(show_hidden, filter);
    }

    pub fn display_path(&self) -> String {
        if self.current_path.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", self.current_path.trim_matches('/'))
        }
    }
}

pub fn visible_indices(
    entries: &[Entry],
    sort_key: SortKey,
    sort_order: SortOrder,
    show_hidden: bool,
    filter: &str,
) -> Vec<usize> {
    let needle = filter.trim().to_lowercase();
    let mut idxs: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| show_hidden || !e.name.starts_with('.'))
        .filter(|(_, e)| needle.is_empty() || e.name.to_lowercase().contains(&needle))
        .map(|(i, _)| i)
        .collect();

    idxs.sort_by(|&a, &b| {
        let ea = &entries[a];
        let eb = &entries[b];
        let dir_cmp = eb.is_dir().cmp(&ea.is_dir());
        if dir_cmp != std::cmp::Ordering::Equal {
            return dir_cmp;
        }
        let ord = match sort_key {
            SortKey::Name => ea.name.to_lowercase().cmp(&eb.name.to_lowercase()),
            SortKey::Size => ea.size.cmp(&eb.size),
            SortKey::Modified => ea.modified_epoch_secs.cmp(&eb.modified_epoch_secs),
        };
        match sort_order {
            SortOrder::Asc => ord,
            SortOrder::Desc => ord.reverse(),
        }
    });
    idxs
}

pub fn parent_path(current: &str) -> String {
    let trimmed = current.trim_matches('/');
    match trimmed.rsplit_once('/') {
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    }
}

pub fn format_epoch_utc(secs: i64) -> String {
    if secs < 0 {
        return "—".to_string();
    }
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;

    // Howard Hinnant's civil-from-days algorithm (UTC).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}")
}

pub fn format_size(bytes: u64, is_dir: bool) -> String {
    if is_dir {
        return "—".to_string();
    }
    if bytes >= 1_073_741_824 {
        format!("{:.2} GiB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MiB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobStatus {
    Running,
    Paused,
    Done,
    Cancelled,
    Failed(String),
}

#[derive(Clone)]
pub struct QueueItem {
    pub id: u64,
    pub label: String,
    pub src_path: String,
    pub dst_path: String,
    pub src_backend: Arc<dyn StorageBackend>,
    pub dst_backend: Arc<dyn StorageBackend>,
    pub dst_pane: usize,
    pub verify: bool,
    pub concurrency: usize,
    pub status: JobStatus,
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub control: TransferControl,
    pub last_bytes: u64,
    pub last_tick: Instant,
    pub rate_mib_s: f64,
}

impl QueueItem {
    pub fn progress_ratio(&self) -> f32 {
        if self.bytes_total > 0 {
            (self.bytes_done as f32 / self.bytes_total as f32).clamp(0.0, 1.0)
        } else if self.files_total > 0 {
            (self.files_done as f32 / self.files_total as f32).clamp(0.0, 1.0)
        } else if self.status == JobStatus::Done {
            1.0
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct ThroughputHistory {
    samples: VecDeque<f64>,
}

impl Default for ThroughputHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl ThroughputHistory {
    pub fn new() -> Self {
        Self {
            samples: VecDeque::from(vec![0.0; SPARKLINE_SAMPLES]),
        }
    }

    pub fn push(&mut self, mib_per_sec: f64) {
        if self.samples.len() >= SPARKLINE_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(mib_per_sec.max(0.0));
    }

    pub fn samples(&self) -> &VecDeque<f64> {
        &self.samples
    }

    pub fn peak(&self) -> f64 {
        self.samples
            .iter()
            .copied()
            .fold(1.0_f64, |acc, v| acc.max(v))
    }

    pub fn latest(&self) -> f64 {
        self.samples.back().copied().unwrap_or(0.0)
    }
}

#[derive(Clone)]
pub struct DragEntry {
    pub source_pane: usize,
    pub name: SharedString,
    pub path: String,
    pub position: Point<Pixels>,
}

impl DragEntry {
    pub fn new(source_pane: usize, name: impl Into<SharedString>, path: String) -> Self {
        Self {
            source_pane,
            name: name.into(),
            path,
            position: Point::default(),
        }
    }

    pub fn at_position(mut self, pos: Point<Pixels>) -> Self {
        self.position = pos;
        self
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
                    .child(format!("Copy {}", self.name)),
            )
    }
}

#[derive(Clone)]
pub enum ActiveModal {
    None,
    Importer(ImportResult),
    Settings,
    Palette,
    Preview(PreviewData),
    NewProfile(ProfileDraft),
    SyncDiff(SyncDiffState),
    SshCmd(SshCmdState),
    NewFolder {
        pane: usize,
        draft: String,
    },
    ConfirmDelete {
        pane: usize,
        path: String,
        name: String,
    },
}

#[derive(Debug, Clone, Copy)]
pub enum PaletteAction {
    CopySelection,
    RefreshActive,
    PreviewSelected,
    EditSelected,
    SyncDiff,
    SshCommand,
    NewProfile,
    ToggleTheme,
    OpenImporter,
    OpenSettings,
    NewFolder,
    ToggleQueue,
}

pub fn palette_items() -> &'static [(&'static str, &'static str, PaletteAction)] {
    &[
        (
            "Copy selected to opposite pane",
            "F5",
            PaletteAction::CopySelection,
        ),
        (
            "Sync diff active pane -> opposite pane",
            "Ctrl+D",
            PaletteAction::SyncDiff,
        ),
        (
            "Run SSH command on active pane",
            "Ctrl+Shift+T",
            PaletteAction::SshCommand,
        ),
        (
            "Quick Look preview selected file",
            "Space",
            PaletteAction::PreviewSelected,
        ),
        (
            "Edit selected file (auto-upload on save)",
            "Ctrl+E",
            PaletteAction::EditSelected,
        ),
        ("Refresh active pane", "F6", PaletteAction::RefreshActive),
        (
            "New connection profile (keychain-backed)",
            "Ctrl+N",
            PaletteAction::NewProfile,
        ),
        (
            "New folder in active pane",
            "Ctrl+Shift+N",
            PaletteAction::NewFolder,
        ),
        (
            "Import profiles (SSH / AWS / FileZilla)",
            "Ctrl+I",
            PaletteAction::OpenImporter,
        ),
        ("Open settings", "Ctrl+,", PaletteAction::OpenSettings),
        (
            "Toggle dark / light theme",
            "Ctrl+T",
            PaletteAction::ToggleTheme,
        ),
        (
            "Toggle transfer queue drawer",
            "Ctrl+J",
            PaletteAction::ToggleQueue,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use fery_core::EntryKind;

    fn mk_entry(name: &str, kind: EntryKind, size: u64) -> Entry {
        Entry {
            path: name.to_string(),
            name: name.to_string(),
            kind,
            size,
            modified_epoch_secs: Some(size as i64),
            etag: None,
        }
    }

    #[test]
    fn visible_indices_puts_dirs_first_and_filters_hidden() {
        let entries = vec![
            mk_entry("zebra.txt", EntryKind::File, 10),
            mk_entry(".secret", EntryKind::File, 5),
            mk_entry("alpha", EntryKind::Dir, 0),
            mk_entry("beta.rs", EntryKind::File, 50),
        ];

        let vis = visible_indices(&entries, SortKey::Name, SortOrder::Asc, false, "");
        let names: Vec<&str> = vis.iter().map(|&i| entries[i].name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "beta.rs", "zebra.txt"]);

        let vis_hidden = visible_indices(&entries, SortKey::Size, SortOrder::Desc, true, "");
        let names_h: Vec<&str> = vis_hidden
            .iter()
            .map(|&i| entries[i].name.as_str())
            .collect();
        assert_eq!(names_h, vec!["alpha", "beta.rs", "zebra.txt", ".secret"]);
    }

    #[test]
    fn parent_path_handles_root_and_nested() {
        assert_eq!(parent_path(""), "");
        assert_eq!(parent_path("docs"), "");
        assert_eq!(parent_path("a/b/c"), "a/b");
        assert_eq!(parent_path("/a/b/"), "a");
    }

    #[test]
    fn formats_utc_timestamps_cleanly() {
        assert_eq!(format_epoch_utc(0), "1970-01-01 00:00");
        assert_eq!(format_epoch_utc(1_766_859_000), "2025-12-27 18:10");
        assert_eq!(format_epoch_utc(-1), "—");
    }

    #[test]
    fn throughput_history_caps_length_and_tracks_peak() {
        let mut hist = ThroughputHistory::new();
        assert_eq!(hist.samples().len(), SPARKLINE_SAMPLES);
        hist.push(12.5);
        hist.push(4.0);
        assert_eq!(hist.samples().len(), SPARKLINE_SAMPLES);
        assert_eq!(hist.latest(), 4.0);
        assert_eq!(hist.peak(), 12.5);
    }
}
