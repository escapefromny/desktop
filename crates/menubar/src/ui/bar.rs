//! The bar's window: the titles, and what becomes of every event.
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use async_channel::Sender;
use gpui::{div, prelude::*, px, rgba, App, Context, Entity, Font, Task, Window, WindowHandle, WindowTextSystem};
use jiff::civil::Weekday;

use super::menu::{self, MenuView};
use super::sources::Doors;
use super::style::{self, BAR, DROP, START};
use crate::bluetooth::Bluetooth;
use crate::bus::Ask;
use crate::clock;
use crate::column::Metrics;
use crate::focus::Shown;
use crate::geometry::{rect, Spot};
use crate::host::{Facts, ToShell};
use crate::leave::{Leaving, FADE};
use crate::power::Power;
use crate::prefs::Prefs;
use crate::rows::{Act, Source};
use crate::net::Net;
use crate::settings::Settings;
use crate::sound::Sound;
use crate::track::{Art, Effect, Track, CREEP, HOLD};
use crate::tray::picture::Picture;
use crate::tray::TrayItem;
use crate::{logo, run, system};

pub mod art;
mod news;
mod pointer;
#[cfg(test)]
mod tests;
mod titles;

pub use pointer::listen;

/// How wide and tall the screen is below the bar in `window`.
fn below(window: &Window, cx: &App) -> (f32, f32) {
    let tall = window.display(cx).map_or(1000.0, |d| f32::from(d.bounds().size.height)) - BAR;
    (f32::from(window.bounds().size.width), tall)
}

pub struct Bar {
    pub track: Track,
    pub font: Font,
    doors: Doors,
    text: Rc<WindowTextSystem>,
    system: Source,
    settings: Settings,
    prefs: Prefs,
    /// The user's own picture, in the skull's place.
    logo: Option<Arc<Picture>>,
    /// What the clock shows.
    time: String,
    /// Keeps the clock going.
    ticking: Task<()>,
    week_start: Weekday,
    power: Power,
    tray: Vec<TrayItem>,
    sound: Option<Sound>,
    net: Net,
    bluetooth: Option<Bluetooth>,
    /// The Wi-Fi menu is open, and networks have been looked for.
    scanned: bool,
    pictures: art::Pictures,
    /// The window's.
    width: f32,
    shown: Option<Shown>,
    /// The window with the focus and how it is, if the shell says.
    focused: (u32, Option<Facts>),
    /// The overview is up, and the app's windows out of sight.
    overview: bool,
    popup: Option<WindowHandle<MenuView>>,
    /// The menu that just closed, on its way out.
    pub leaving: Option<Leaving>,
    /// A menu is scrolling under a resting pointer.
    creeping: bool,
}

impl Bar {
    pub fn new(doors: Doors, window: &Window, cx: &mut Context<Bar>) -> Bar {
        let settings = Settings::read();
        let prefs = Prefs::read();
        let logo = logo::load(prefs.logo.as_deref());
        let font = gpui::font(settings.font.clone());
        let text = window.text_system().clone();
        let metrics = Metrics {
            label: style::ruler(text.clone(), font.clone(), style::MENU_SIZE),
            keys: style::ruler(text.clone(), font.clone(), style::KEYS_SIZE),
            room: rect(0.0, BAR + DROP, 0.0, 0.0),
        };
        let login = std::env::var("USER").unwrap_or_default();
        let passwd = run::output(&["getent", "passwd", &login]);
        let system = Source::Rows(system::rows(system::store(), system::person(&passwd)));
        let mut bar = Bar {
            track: Track::new(metrics), font, doors, text, system, shown: None, focused: (0, None), overview: false, popup: None, leaving: None,
            creeping: false, settings, prefs, logo, time: String::new(), ticking: Task::ready(()), week_start: clock::local_week_start(),
            power: Power::default(), tray: vec![], pictures: art::Pictures::default(), sound: None, net: Net::default(), bluetooth: None, scanned: false,
            width: f32::from(window.bounds().size.width),
        };
        bar.keep_pictures(cx);
        bar.tell_time();
        bar.keep_time(cx);
        bar
    }

    fn apply(&mut self, effect: Effect, cx: &mut Context<Self>) {
        match effect {
            Effect::Nothing => return,
            Effect::Redraw => {}
            Effect::Fetch { ticket, id } => {
                let _ = self.whom(&id).try_send(Ask::Open { ticket, id });
            }
            Effect::Hold => {
                cx.spawn(async move |bar, cx| {
                    cx.background_executor().timer(HOLD).await;
                    let _ = bar.update(cx, |bar, cx| {
                        let effect = bar.track.settle();
                        bar.apply(effect, cx);
                    });
                })
                .detach();
                return;
            }
            Effect::Do(act) => {
                self.see_out(Some(act), cx);
            }
            Effect::Say(act) => {
                self.perform(&act);
                self.rearrange(cx);
            }
            Effect::Close => self.see_out(None, cx),
        }
        self.look_around();
        cx.notify();
    }

    /// Who knows about submenu `id`.
    fn whom(&self, id: &str) -> &Sender<Ask> {
        if id.starts_with(crate::tray::menu::PREFIX) { &self.doors.tray } else { &self.doors.ask }
    }

    fn perform(&mut self, act: &Act) {
        if let Some(command) = run::command(act) {
            run::start(&command);
            if let Some(host) = self.doors.host.as_ref().filter(|_| self.overview) {
                let _ = host.try_send(ToShell::LeaveOverview);
            }
            return;
        }
        // Shown at once, and corrected if it is refused.
        match act.clone() {
            Act::Sound(wish) => {
                self.sound.iter_mut().for_each(|s| s.foresee(&wish));
                let _ = self.doors.sound.try_send(wish);
            }
            Act::Wifi(wish) => {
                self.net.wifi.iter_mut().for_each(|w| w.foresee(&wish));
                let _ = self.doors.wifi.try_send(wish);
            }
            Act::Bluetooth(wish) => {
                self.bluetooth.iter_mut().for_each(|b| b.foresee(&wish));
                let _ = self.doors.bluetooth.try_send(wish);
            }
            Act::Daemon { menu, id, action } => {
                let _ = self.whom(&menu).try_send(Ask::Activate { menu, id, action });
            }
            Act::Window(act) => self.ask_shell(|window| ToShell::Act { window, act }),
            Act::Keys(keys) => self.ask_shell(|window| ToShell::Keys { window, keys }),
            Act::PowerMode(mode) => {
                let _ = self.doors.ask.try_send(Ask::PowerMode(mode));
            }
            // A command, or done by the menu itself.
            Act::Url(_) | Act::Exec(_) | Act::System(_) | Act::AskPassword { .. } => {}
        }
    }

    /// Asks the shell for something in the window whose menus these are.
    fn ask_shell(&self, what: impl FnOnce(u32) -> ToShell) {
        if let (Some(host), Some(shown)) = (&self.doors.host, &self.shown) {
            let _ = host.try_send(what(shown.window));
        }
    }

    /// Lets the menu that just closed blink and fade, and does `act` between.
    fn see_out(&mut self, act: Option<Act>, cx: &mut Context<Self>) {
        let menu = self.track.take_closed().filter(|_| self.settings.animate && self.popup.is_some());
        let Some(menu) = menu else {
            if let Some(act) = act {
                self.perform(&act);
            }
            return self.dismiss(cx);
        };
        let leaving = Leaving { menu, since: Instant::now() };
        let (since, wait) = (leaving.since, leaving.wait());
        self.leaving = Some(leaving);
        cx.spawn(async move |bar, cx| {
            if let Some(act) = act {
                cx.background_executor().timer(wait).await;
                let _ = bar.update(cx, |bar, cx| {
                    bar.perform(&act);
                    cx.notify();
                });
            }
            cx.background_executor().timer(FADE).await;
            let _ = bar.update(cx, |bar, cx| {
                // Unless another menu opened, or it closed, meanwhile.
                if bar.leaving.take_if(|l| l.since == since).is_some() {
                    bar.dismiss(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Scrolls for as long as the pointer rests on a menu's arrow.
    fn creep(&mut self, cx: &mut Context<Self>) {
        if self.creeping || !self.track.creeps() {
            return;
        }
        self.creeping = true;
        cx.spawn(async move |bar, cx| {
            loop {
                cx.background_executor().timer(CREEP).await;
                let on = bar.update(cx, |bar, cx| {
                    bar.creeping = bar.track.creep() == Effect::Redraw;
                    cx.notify();
                    bar.creeping
                });
                if !on.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Takes the popup away. Later, because its own event may have asked.
    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.leaving = None;
        if let Some(popup) = self.popup.take() {
            cx.defer(move |cx| {
                let _ = popup.update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    /// `main`: in the bar's window, not the popup.
    fn press(&mut self, p: Spot, main: bool, window: &mut Window, cx: &mut Context<Self>) {
        let was = self.track.title().is_some();
        if main && self.popup.is_none() {
            // A menu whose rows are known is laid out by the press itself.
            let (wide, tall) = below(window, cx);
            // Some space at the edges for the shadow.
            self.track.set_room(rect(START, BAR + DROP, wide - 2.0 * START, tall - 4.0 * DROP));
        }
        let effect = self.track.press(p);
        if main && !was && self.track.title().is_none() {
            // Nothing there to press, so drag the window by it.
            if self.doors.host.is_none() {
                window.start_window_move();
            }
            return;
        }
        if self.track.title().is_some() {
            // The popup of a menu still fading serves this one.
            self.leaving = None;
            if main && self.popup.is_none() {
                menu::open(cx.entity(), below(window, cx), window, cx);
            }
        }
        self.apply(effect, cx);
    }

    /// The popup is up; when it goes for any reason, so does the menu.
    pub fn opened(&mut self, popup: WindowHandle<MenuView>, view: &Entity<MenuView>, cx: &mut Context<Self>) {
        self.popup = Some(popup);
        if self.track.title().is_none() {
            // Closed again before it was up.
            self.dismiss(cx);
        }
        cx.observe_release(view, move |bar, _, cx| {
            if bar.popup == Some(popup) {
                bar.popup = None;
                bar.leaving = None;
                bar.track.close();
                cx.notify();
            }
        })
        .detach();
    }

    pub fn paste(&mut self, text: &str, cx: &mut Context<Self>) {
        let effect = self.track.paste(text);
        self.apply(effect, cx);
    }

    pub fn key(&mut self, key: &str, typed: Option<&str>, cx: &mut Context<Self>) {
        let effect = self.track.type_key(key, typed, Instant::now());
        self.apply(effect, cx);
    }
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.bounds().size.width);
        if width != self.width {
            self.width = width;
            self.lay_out();
        }
        let seen_out = self.leaving.as_ref().filter(|l| l.look(Instant::now()).title).map(|l| l.menu.title);
        let open = self.track.title().or(seen_out);
        let titles = self.track.titles.iter().enumerate().map(|(i, t)| {
            let r = t.rect;
            let cell = div().absolute().left(px(r.x)).top(px(3.)).w(px(r.w)).h(px(r.h - 6.)).rounded(px(6.))
                .flex().items_center().justify_center().whitespace_nowrap()
                .when(open == Some(i), |d| d.bg(rgba(style::TITLE_HOT)));
            let art = art::draw(&t.art, &self.pictures);
            match i {
                1 if self.in_front().is_some() => cell.text_color(gpui::white()).child(
                    div().relative().child(t.label.clone())
                        .child(div().absolute().top_0().left(px(style::BOLDER)).child(t.label.clone())),
                ),
                _ if matches!(t.art, Art::Tray(_)) => cell.gap(px(style::GAP)).children(art).children((!t.label.is_empty()).then(|| t.label.clone())),
                _ => cell.gap(px(style::GAP)).children((!t.label.is_empty()).then(|| t.label.clone())).children(art),
            }
        }).collect::<Vec<_>>();
        div().size_full().relative().bg(rgba(self.prefs.bar_fill())).font(self.font.clone())
            .text_size(px(style::TITLE_SIZE)).text_color(rgba(style::TITLE_TEXT))
            .children(titles)
            .child(listen(cx.entity(), 0.0, true))
    }
}
