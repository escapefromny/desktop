//! The colours everything is drawn in, which are the desktop's.
//!
//! A [`System`] is what the desktop says of its look: dark or light, the
//! accent colour, whether it wants more contrast, and on KDE and macOS their
//! own colours. A [`Theme`] is what ours have from that, by what it is for. A
//! program calls [`answer`] first of all and [`follow`] once as it starts, and
//! draws with [`Theme::get`].
//!
//! Without the desktop's word it is dark, as the bar is.
pub mod adwaita;
#[cfg(target_os = "macos")]
mod appkit;
pub mod color;
pub mod kde;
#[cfg(target_os = "linux")]
mod libadwaita;
pub mod mac;
#[cfg(target_os = "linux")]
pub mod portal;

use gpui::{App, Global, Rgba};

use color::{faded, mix};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scheme {
    Light,
    #[default]
    Dark,
}

/// What the desktop says of its look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct System {
    pub scheme: Scheme,
    /// None: it has none, or does not say.
    pub accent: Option<Rgba>,
    /// It is to be easier to make out.
    pub contrast: bool,
    /// The colours it has of its own, if it says.
    pub own: Option<Own>,
}

/// A desktop's own colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Own {
    Adwaita(adwaita::Colors),
    Kde(kde::Colors),
    Mac(mac::Colors),
}

/// Colours by what they are for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// A bar along the screen's edge, when it is solid.
    pub bar: Rgba,
    /// A menu, and the line around it and between its rows.
    pub fill: Rgba,
    pub edge: Rgba,
    pub text: Rgba,
    /// Text beside the main one, like a key.
    pub faint: Rgba,
    /// What cannot be chosen.
    pub dim: Rgba,
    /// The highlight, which has the accent colour, and what is written on it.
    pub hot: Rgba,
    pub on_hot: Rgba,
    /// Text to click.
    pub link: Rgba,
    /// Where one types.
    pub field: Rgba,
    /// Behind a button under the pointer.
    pub hover: Rgba,
    /// A switch that is off, and what a slider slides in.
    pub trough: Rgba,
    /// What is moved on those.
    pub knob: Rgba,
    /// What a window of a program's own is made of.
    pub app: Surfaces,
}

/// The colours of a window and what is in it. The rest is as in menus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surfaces {
    pub window: Rgba,
    pub text: Rgba,
    /// Text beside the main one.
    pub faint: Rgba,
    /// Around what can be clicked.
    pub edge: Rgba,
    /// Behind a list or a text of some length.
    pub view: Rgba,
    pub sidebar: Rgba,
    /// The sidebar while another window is in use.
    pub sidebar_away: Rgba,
    pub sidebar_text: Rgba,
    pub sidebar_edge: Rgba,
    /// A group of rows, and the lines between them.
    pub card: Rgba,
    pub card_edge: Rgba,
    /// Text that says so: something is lost or wrong, well, or nearly.
    pub danger: Rgba,
    pub good: Rgba,
    pub warn: Rgba,
}

impl Global for Theme {}

impl Default for Theme {
    fn default() -> Theme {
        Theme::of(&System::default())
    }
}

impl Theme {
    pub fn of(system: &System) -> Theme {
        match &system.own {
            Some(Own::Adwaita(colors)) => colors.theme(system),
            Some(Own::Kde(colors)) => colors.theme(system),
            Some(Own::Mac(colors)) => colors.theme(),
            // GNOME's, which also do for a desktop that has none to tell of.
            None => adwaita::Colors::documented(system).theme(system),
        }
    }

    /// The one to draw with now.
    pub fn get(cx: &App) -> Theme {
        cx.try_global().copied().unwrap_or_default()
    }

    /// Has everything drawn with this from now on.
    pub fn set(self, cx: &mut App) {
        if cx.try_global() != Some(&self) {
            cx.set_global(self);
            cx.refresh_windows();
        }
    }

    /// What is written in a window is lighter than the window.
    pub fn dark(&self) -> bool {
        let sum = |c: Rgba| c.r + c.g + c.b;
        sum(self.app.text) > sum(self.app.window)
    }

    /// A switch's background. On a highlighted row it has to differ from the
    /// highlight, which has the same colour.
    pub fn switch(&self, on: bool, hot: bool) -> Rgba {
        match (on, hot) {
            (true, true) => mix(self.hot, gpui::rgb(0), 0.42),
            (true, false) => self.hot,
            (false, true) => faded(self.on_hot, 0.25),
            (false, false) => self.trough,
        }
    }
}

/// Call it first of all in a program that is to have GNOME's colours: it is
/// started once more to ask for them, and ends here then (`libadwaita.rs`).
pub fn answer() {
    #[cfg(target_os = "linux")]
    libadwaita::answer();
}

/// How long a program waits to hear of its colours before it goes on without.
#[cfg(target_os = "linux")]
const FIRST: std::time::Duration = std::time::Duration::from_secs(1);

/// Has the program look as the desktop does, and change when it does. What
/// goes wrong is said to `log`.
pub fn follow(log: fn(std::fmt::Arguments<'_>), cx: &mut App) {
    Theme::default().set(cx);
    #[cfg(target_os = "linux")]
    {
        let (tell, heard) = async_channel::unbounded();
        let (known, first) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let tell = move |system| {
                let told = tell.send_blocking(system).is_ok();
                let _ = known.send(());
                told
            };
            portal::follow(tell, log);
        });
        // So that the first window is not in other colours for a moment. It is
        // longer if the portal is yet to start.
        let _ = first.recv_timeout(FIRST);
        if let Ok(system) = heard.try_recv() {
            Theme::of(&system).set(cx);
        }
        cx.spawn(async move |cx| {
            while let Ok(system) = heard.recv().await {
                cx.update(|cx| Theme::of(&system).set(cx));
            }
        })
        .detach();
    }
    #[cfg(target_os = "macos")]
    match objc2::MainThreadMarker::new() {
        Some(main) => {
            let changed = appkit::watch(main);
            Theme::of(&appkit::ask(main)).set(cx);
            cx.spawn(async move |cx| {
                while changed.recv().await.is_ok() {
                    cx.update(|cx| Theme::of(&appkit::ask(main)).set(cx));
                }
            })
            .detach();
        }
        None => log(format_args!("can only ask macOS for its colours on the main thread")),
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    log(format_args!("does not know how to ask this system for its colours"));
}

#[cfg(test)]
mod tests;
