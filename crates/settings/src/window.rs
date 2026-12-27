//! Frameless client-side-decorated Settings window setup and live channel wiring.

use std::path::PathBuf;

use gpui::{
    App, Bounds, Pixels, Size, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowOptions, prelude::*, px, size,
};

use crate::adwaita;
use crate::gsettings::Store;
use crate::title_bar;
use crate::tray_config;
use crate::ui::SettingsView;
use crate::window_frame::WindowFrame;

pub const APP_NAME: &str = "EscapeFromNY Settings";
pub const APP_ID: &str = "org.escapefromny.Settings";

pub const DEFAULT_SIZE: Size<Pixels> = size(px(860.0), px(640.0));
pub const MIN_SIZE: Size<Pixels> = size(px(720.0), px(520.0));

/// Opens the main Settings window and subscribes it to live appearance and
/// GSettings updates.
pub fn open_window(store: Store, tray_path: PathBuf, cx: &mut App) {
    let appearance = adwaita::read_appearance();
    let appearance_rx = adwaita::watch_appearance();
    let tray_rx = tray_config::watch_live_items();
    let monitor = store.watch().ok();
    let monitor_rx = monitor.as_ref().map(|m| m.receiver().clone());
    let initial = store.load();
    let reload_store = store.clone();

    let surface = WindowFrame::surface_for(DEFAULT_SIZE);
    let bounds = Bounds::centered(None, surface, cx);
    let min_surface = WindowFrame::surface_for(MIN_SIZE);

    let opening = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(APP_NAME.into()),
                appears_transparent: true,
                traffic_light_position: Some(title_bar::system_button_position()),
            }),
            app_owns_titlebar_drag: true,
            window_decorations: Some(WindowDecorations::Client),
            window_background: WindowBackgroundAppearance::Transparent,
            app_id: Some(APP_ID.into()),
            window_min_size: Some(min_surface),
            ..WindowOptions::default()
        },
        move |window, cx| {
            cx.new(|cx| {
                SettingsView::new(store, tray_path, appearance, initial, monitor, window, cx)
            })
        },
    );

    cx.spawn(async move |cx| {
        let Ok(window) = opening.await else {
            cx.update(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            });
            return;
        };

        // Live portal appearance watcher (color-scheme, accent-color, font).
        let appearance_window = window;
        cx.spawn(async move |cx| {
            while let Ok(next) = appearance_rx.recv().await {
                let updated = appearance_window.update(cx, |view, _, cx| {
                    view.set_appearance(next, cx);
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
        // Live StatusNotifierWatcher tray item updates (new/closed tray apps).
        let tray_window = window;
        cx.spawn(async move |cx| {
            while let Ok(items) = tray_rx.recv().await {
                let updated = tray_window.update(cx, |view, _, cx| {
                    view.set_live_tray_items(items, cx);
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();

        // Live GSettings monitor watcher. `SettingsView` owns `Monitor`, so closing
        // the window drops `Monitor`, killing/reaping `gsettings monitor` and closing `rx`.
        if let Some(rx) = monitor_rx {
            let gsettings_window = window;
            cx.spawn(async move |cx| {
                while rx.recv().await.is_ok() {
                    // Coalesce rapid bursts of key changes into a single reload.
                    while rx.try_recv().is_ok() {}
                    let (tx, done) = async_channel::bounded(1);
                    let store_bg = reload_store.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send_blocking(store_bg.load());
                    });
                    if let Ok(fresh) = done.recv().await {
                        let updated = gsettings_window.update(cx, |view, _, cx| {
                            view.apply_external_settings(fresh, cx);
                        });
                        if updated.is_err() {
                            break;
                        }
                    }
                }
            })
            .detach();
        }
    })
    .detach();
}
