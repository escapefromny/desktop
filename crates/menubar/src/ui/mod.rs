//! The gpui side: the bar's window, and one popup under it for the menus.
mod assets;
mod bar;
pub(crate) mod head;
mod look;
mod menu;
mod sources;
mod style;

use gpui::{
    prelude::*, px, size, App, Bounds, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions,
};

use crate::log;
use assets::Assets;
use bar::Bar;
use sources::Change;

pub const APP_ID: &str = "com.escapefromny.menubar";
/// The plain window's width.
const WIDTH: f32 = 1140.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// In a window like any other.
    Window,
    /// The same, with a made-up app and computer.
    Demo,
    /// In the panel's place, by the shell that started it.
    Hosted,
}

/// Runs the bar until its window is closed, or its shell is gone.
pub fn run(mode: Mode) -> Result<(), String> {
    // First of all: this takes the Wayland connection the shell started the bar
    // with, and keeps it from the programs the bar starts. One that had it too
    // would keep the bar's window on the screen after the bar is killed.
    let application = gpui_platform::application().with_assets(Assets);
    let sources::Started { doors, changes, screen, prefs_watch: _prefs_watch } = sources::start(mode)?;
    let width = screen.map_or(WIDTH, |s| s.width);
    application.run(move |cx: &mut App| {
        efnyui::theme::follow(|m| log::line(m), cx);
        let options = WindowOptions {
            titlebar: None,
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(Default::default(), size(px(width), px(style::BAR))))),
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            is_resizable: false,
            focus: false,
            app_id: Some(APP_ID.into()),
            ..Default::default()
        };
        let window = cx.open_window(options, move |window, cx| cx.new(|cx| Bar::new(doors, window, cx)));
        cx.spawn(async move |cx| {
            let window = match window.await {
                Ok(w) => w,
                Err(e) => {
                    log::line(format_args!("could not open the bar's window: {e}"));
                    std::process::exit(1);
                }
            };
            while let Ok(change) = changes.recv().await {
                let told = window.update(cx, |bar, window, cx| match change {
                    Change::Settings(s) => bar.follow(s, cx),
                    Change::Prefs(p) => bar.follow_prefs(p, cx),
                    Change::Power(p) => bar.power(p, cx),
                    Change::Tray(t) => bar.tray(t, cx),
                    Change::Sound(s) => bar.sound(s, cx),
                    Change::Net(n) => bar.net(n, cx),
                    Change::Bluetooth(b) => bar.bluetooth(b, cx),
                    Change::Host(said) => bar.told(said, window, cx),
                    Change::News(n) => bar.hear(n, cx),
                });
                if told.is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
    Ok(())
}
