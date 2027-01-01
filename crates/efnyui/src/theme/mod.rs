//! The colours everything is drawn in, which are the desktop's.
//!
//! A [`System`] is what the desktop says of its look: dark or light, the
//! accent colour, whether it wants more contrast, and on KDE the colours of
//! its scheme. A [`Theme`] is what ours have from that, by what it is for. A
//! program calls [`follow`] once as it starts, and draws with [`Theme::get`].
//!
//! Without the desktop's word it is dark, as the bar is.
mod adwaita;
pub mod color;
pub mod kde;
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
    /// KDE's own colours, on KDE.
    pub kde: Option<kde::Colors>,
}

/// Colours by what they are for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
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
}

impl Global for Theme {}

impl Default for Theme {
    fn default() -> Theme {
        Theme::of(&System::default())
    }
}

impl Theme {
    pub fn of(system: &System) -> Theme {
        match &system.kde {
            Some(colors) => colors.theme(system),
            // GNOME's, which also do for a desktop that has none to tell of.
            None => adwaita::theme(system),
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

/// Has the program look as the desktop does, and change when it does. What
/// goes wrong is said to `log`.
pub fn follow(log: fn(std::fmt::Arguments<'_>), cx: &mut App) {
    Theme::default().set(cx);
    #[cfg(target_os = "linux")]
    {
        let (tell, heard) = async_channel::unbounded();
        // Asking may take a while, if the portal is yet to start.
        std::thread::spawn(move || portal::follow(move |system| tell.send_blocking(system).is_ok(), log));
        cx.spawn(async move |cx| {
            while let Ok(system) = heard.recv().await {
                cx.update(|cx| Theme::of(&system).set(cx));
            }
        })
        .detach();
    }
    #[cfg(not(target_os = "linux"))]
    log(format_args!("does not know how to ask this system for its colours"));
}

#[cfg(test)]
mod tests;
