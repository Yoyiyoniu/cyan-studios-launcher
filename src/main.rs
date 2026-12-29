//! Cyan Studios Launcher: interfaz nativa con GPUI.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod avatar;
mod components;
mod phrases;
mod runtime;
mod theme;
mod views;

use anyhow::{Result, anyhow};
use gpui::{
    App, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use launcher_core::{LauncherConfig, LauncherPaths};
use tracing_subscriber::EnvFilter;

use crate::app::{CloseModal, FocusNext, FocusPrevious, LauncherApp};
use crate::runtime::CoreRuntime;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let paths = LauncherPaths::discover();
    let config = LauncherConfig::discover();
    let (runtime, messages) =
        CoreRuntime::new(paths.clone(), config).map_err(|error| anyhow!(error))?;

    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            assets::load_fonts(cx);
            cx.bind_keys([
                KeyBinding::new("escape", CloseModal, None),
                KeyBinding::new("tab", FocusNext, None),
                KeyBinding::new("shift-tab", FocusPrevious, None),
            ]);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1100.), px(700.)),
                    cx,
                ))),
                window_min_size: Some(size(px(960.), px(600.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Cyan Studios Launcher".into()),
                    ..Default::default()
                }),
                app_id: Some("cyan-studios-launcher".into()),
                icon: assets::window_icon(),
                ..Default::default()
            };
            let window = cx.open_window(options, |window, cx| {
                cx.new(|cx| LauncherApp::new(window, cx, paths, runtime, messages))
            });
            cx.spawn(async move |cx| {
                if let Err(error) = window.await {
                    tracing::error!(%error, "no se pudo abrir la ventana");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}
