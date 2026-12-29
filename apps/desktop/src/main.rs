#![forbid(unsafe_code)]

mod app;
mod app_actions;
mod app_keys;
mod app_tools;
mod connect;
mod demo;
mod edit_on_save;
mod history;
mod icons;
mod importer_view;
mod modals_view;
mod nav;
mod pane_row;
mod pane_view;
mod preview;
mod preview_view;
mod profile_modal;
mod queue_view;
mod runtime;
mod selection;
mod settings;
mod settings_view;
mod sidebar_view;
mod ssh_view;
mod state;
mod sync_view;
mod theme;
mod ui;

use app::{FeryApp, LaunchConfig};
use demo::{parse_modal_arg, parse_theme_arg};
use gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use runtime::TokioBridge;
use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .init();

    let args: Vec<String> = std::env::args().collect();
    let cfg = LaunchConfig {
        smoke_test: args.iter().any(|a| a == "--smoke-test"),
        demo: args.iter().any(|a| a == "--demo"),
        theme: parse_theme_arg(&args),
        modal: parse_modal_arg(&args),
    };
    let bridge = match TokioBridge::new() {
        Ok(b) => b,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };

    application()
        .with_assets(icons::FeryAssets)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1360.0), px(840.0)), cx);
            let bridge_for_view = bridge.clone();
            let launch_cfg = LaunchConfig {
                smoke_test: cfg.smoke_test,
                demo: cfg.demo,
                theme: cfg.theme,
                modal: cfg.modal.clone(),
            };
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("Fery".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |_, cx| cx.new(|cx| FeryApp::new(bridge_for_view, launch_cfg, cx)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
