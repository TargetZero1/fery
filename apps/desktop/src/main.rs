#![forbid(unsafe_code)]

mod app;
mod app_actions;
mod app_tools;
mod connect;
mod edit_on_save;
mod modals_view;
mod pane_view;
mod preview;
mod preview_view;
mod profile_modal;
mod queue_view;
mod runtime;
mod settings;
mod sidebar_view;
mod state;
mod theme;

use app::FeryApp;
use gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use runtime::TokioBridge;
use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .init();

    let smoke_test = std::env::args().any(|a| a == "--smoke-test");
    let bridge = match TokioBridge::new() {
        Ok(b) => b,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };

    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1360.0), px(840.0)), cx);
        let bridge_for_view = bridge.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| cx.new(|cx| FeryApp::new(bridge_for_view, smoke_test, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
