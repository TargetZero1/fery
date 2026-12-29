use crate::app::FeryApp;
use crate::connect::PaneSource;
use crate::state::{JobStatus, QueueItem};
use crate::theme::ThemeMode;
use fery_cloud::CloudBackend;
use fery_core::{AuthRef, Protocol, RemoteProfile, StorageBackend};
use fery_transfer::TransferControl;
use gpui::Context;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

pub fn seed_demo_workspace(
    app: &mut FeryApp,
    initial_modal: Option<&str>,
    cx: &mut Context<FeryApp>,
) {
    let base = std::env::temp_dir().join("fery-demo");
    let local_dir = base.join("local-release");
    let remote_dir = base.join("r2-prod-assets");
    let _ = fs::remove_dir_all(&base);
    let _ = fs::create_dir_all(local_dir.join("configs"));
    let _ = fs::create_dir_all(local_dir.join("assets"));
    let _ = fs::create_dir_all(remote_dir.join("configs"));
    let _ = fs::create_dir_all(remote_dir.join("backups"));

    let local_files = [
        ("Cargo.toml", 2_410usize),
        ("fery-desktop.exe", 12_849_664 / 64),
        ("fery-cli.exe", 7_009_280 / 64),
        ("README.md", 6_140),
        ("CHANGELOG.md", 4_320),
        ("configs/nginx.conf", 1_920),
        ("configs/r2-cors.json", 840),
        ("assets/fery.svg", 712),
        ("assets/social.png", 94_200),
    ];
    for (rel, sz) in local_files {
        let p = local_dir.join(rel);
        let _ = fs::write(&p, vec![b'F'; sz]);
    }
    let _ = fs::write(remote_dir.join("Cargo.toml"), vec![b'F'; 2_410]);
    let _ = fs::write(remote_dir.join("README.md"), vec![b'X'; 4_800]);
    let _ = fs::write(remote_dir.join("configs/nginx.conf"), vec![b'F'; 1_920]);
    let _ = fs::write(remote_dir.join("old-release-0.1.zip"), vec![b'Z'; 42_000]);

    let mut sftp_p = RemoteProfile::new("prod-web", Protocol::Sftp);
    sftp_p.host = Some("prod.example.com".into());
    sftp_p.port = Some(22);
    sftp_p.username = Some("deploy".into());
    sftp_p.auth = AuthRef::SshKeyFile {
        path: PathBuf::from("~/.ssh/id_ed25519"),
    };
    let mut r2_p = RemoteProfile::new("r2-assets", Protocol::R2);
    r2_p.bucket = Some("prod-assets".into());
    let mut gcs_p = RemoteProfile::new("gcs-backups", Protocol::Gcs);
    gcs_p.bucket = Some("nightly-backups".into());
    let mut az_p = RemoteProfile::new("azure-logs", Protocol::Azblob);
    az_p.bucket = Some("app-logs".into());
    app.profiles = vec![sftp_p, r2_p, gcs_p, az_p];

    if let (Ok(lb), Ok(rb)) = (
        CloudBackend::local(&local_dir),
        CloudBackend::local(&remote_dir),
    ) {
        let lb_arc: Arc<dyn StorageBackend> = Arc::new(lb);
        let rb_arc: Arc<dyn StorageBackend> = Arc::new(rb);
        app.panes[0].source = PaneSource::Local(local_dir.clone());
        app.panes[0].backend = Some(Arc::clone(&lb_arc));
        app.panes[1].source = PaneSource::LabeledLocal {
            label: "prod-assets".into(),
            badge: "R2",
            root: remote_dir.clone(),
        };
        app.panes[1].backend = Some(Arc::clone(&rb_arc));

        let now = Instant::now();
        app.queue.push(QueueItem {
            id: 901,
            label: "assets/social.png -> r2://prod-assets".into(),
            src_path: "assets/social.png".into(),
            dst_path: "assets/social.png".into(),
            src_backend: Arc::clone(&lb_arc),
            dst_backend: Arc::clone(&rb_arc),
            dst_pane: 1,
            verify: true,
            concurrency: 8,
            status: JobStatus::Done,
            files_done: 14,
            files_total: 14,
            bytes_done: 48_234_496,
            bytes_total: 48_234_496,
            control: TransferControl::new(),
            last_bytes: 48_234_496,
            last_tick: now,
            rate_mib_s: 112.4,
        });
        app.history.record_outcome(
            "configs/r2-cors.json -> r2://prod-assets".into(),
            &JobStatus::Done,
            1,
            840,
            42.0,
            true,
        );
        for v in [
            18.0, 36.0, 54.0, 82.0, 96.0, 108.0, 119.5, 112.4, 98.0, 116.2, 121.0, 109.8,
        ] {
            app.throughput.push(v);
        }

        let show_hidden = app.settings.show_hidden;
        if let Ok(entries) = futures_lite_list(&local_dir) {
            app.panes[0].entries = entries;
            app.panes[0].recompute_visible(show_hidden, "");
            let len = app.panes[0].visible.len();
            if len >= 4 {
                app.panes[0].selection.click(2, false, false, len);
                app.panes[0].selection.click(3, true, false, len);
            }
        }
        if let Ok(entries) = futures_lite_list(&remote_dir) {
            app.panes[1].entries = entries;
            app.panes[1].recompute_visible(show_hidden, "");
        }
        app.status_banner = "Synced 14 files (46.0 MiB) at 112.4 MiB/s [BLAKE3 verified]".into();
    }

    match initial_modal {
        Some("sync") => app.open_sync_diff_modal(cx),
        Some("importer") => {
            app.modal = crate::state::ActiveModal::Importer(demo_import_result());
        }
        Some("palette") => {
            app.modal = crate::state::ActiveModal::Palette;
        }
        Some("settings") => {
            app.modal = crate::state::ActiveModal::Settings;
        }
        _ => {}
    }
    cx.notify();
}

fn demo_import_result() -> fery_import::ImportResult {
    let mut prod_web = RemoteProfile::new("prod-web", Protocol::Sftp);
    prod_web.host = Some("prod.example.com".into());
    prod_web.port = Some(22);
    prod_web.username = Some("deploy".into());

    let mut r2_assets = RemoteProfile::new("r2-assets", Protocol::R2);
    r2_assets.bucket = Some("prod-assets".into());

    let mut staging_s3 = RemoteProfile::new("staging-s3", Protocol::S3);
    staging_s3.bucket = Some("staging-builds".into());

    let mut legacy_sftp = RemoteProfile::new("legacy-sftp", Protocol::Sftp);
    legacy_sftp.host = Some("files.acme.dev".into());
    legacy_sftp.port = Some(2222);

    fery_import::ImportResult {
        profiles: vec![prod_web, r2_assets, staging_s3, legacy_sftp],
        warnings: vec![
            "FileZilla entry 'legacy-sftp': embedded password was stripped; store credentials in the OS keychain.".into(),
        ],
    }
}

fn futures_lite_list(dir: &PathBuf) -> std::io::Result<Vec<fery_core::Entry>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = if meta.is_dir() {
            fery_core::EntryKind::Dir
        } else {
            fery_core::EntryKind::File
        };
        out.push(fery_core::Entry {
            path: name.clone(),
            name,
            kind,
            size: if meta.is_dir() { 0 } else { meta.len() },
            modified_epoch_secs: Some(1_766_902_200),
            etag: None,
        });
    }
    Ok(out)
}

pub fn parse_theme_arg(args: &[String]) -> Option<ThemeMode> {
    let idx = args.iter().position(|a| a == "--theme")?;
    match args.get(idx + 1).map(String::as_str) {
        Some("light") => Some(ThemeMode::Light),
        Some("dark") => Some(ThemeMode::Dark),
        _ => None,
    }
}

pub fn parse_modal_arg(args: &[String]) -> Option<String> {
    let idx = args.iter().position(|a| a == "--modal")?;
    args.get(idx + 1).cloned()
}
