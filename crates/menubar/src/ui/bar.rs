//! The bar's window: the titles, and what becomes of every event.
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use async_channel::Sender;
use gpui::{div, prelude::*, px, App, Context, Rgba, Task, Window, WindowTextSystem};
use jiff::civil::Weekday;

use super::look::Look;
use super::menu;
use super::sources::Doors;
use super::style::{self, BAR, DROP, START};
use crate::bluetooth::Bluetooth;
use crate::bus::Ask;
use crate::clock;
use efnyui::menu::column::Metrics;
use crate::focus::Shown;
use efnyui::geometry::{rect, Spot};
use crate::host::{Facts, ToShell};
use efnyui::menu::host::{Host, Menus};
use efnyui::menu::listen::listen;
use efnyui::theme::Theme;
use crate::power::Power;
use crate::prefs::Prefs;
use crate::rows::{Act, Source};
use crate::net::Net;
use crate::settings::Settings;
use crate::sound::Sound;
use crate::track::{Art, Track};
use crate::tray::picture::Picture;
use crate::tray::TrayItem;
use crate::{logo, run, system};

pub mod art;
mod news;
#[cfg(test)]
mod tests;
mod titles;

/// How wide and tall the screen is below the bar in `window`.
fn below(window: &Window, cx: &App) -> (f32, f32) {
    let tall = window.display(cx).map_or(1000.0, |d| f32::from(d.bounds().size.height)) - BAR;
    (f32::from(window.bounds().size.width), tall)
}

pub struct Bar {
    pub menus: Menus<Act>,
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
    /// The wallpaper behind the bar, if the shell says.
    behind: Option<Rgba>,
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
            menus: Menus::new(Track::new(metrics), font, settings.animate), doors, text, system, shown: None, focused: (0, None), overview: false, behind: None, settings, prefs, logo, time: String::new(), ticking: Task::ready(()), week_start: clock::local_week_start(),
            power: Power::default(), tray: vec![], pictures: art::Pictures::default(), sound: None, net: Net::default(), bluetooth: None, scanned: false,
            width: f32::from(window.bounds().size.width),
        };
        bar.keep_pictures(cx);
        bar.tell_time();
        bar.keep_time(cx);
        bar
    }

    fn look(&self, cx: &App) -> Look {
        // The overview has the shell's own background, which is always dark.
        Look::new(self.prefs.opacity, self.behind.filter(|_| !self.overview), &Theme::get(cx))
    }

    /// Who knows about submenu `id`.
    fn whom(&self, id: &str) -> &Sender<Ask> {
        if id.starts_with(crate::tray::menu::PREFIX) { &self.doors.tray } else { &self.doors.ask }
    }

    /// Asks the shell for something in the window whose menus these are.
    fn ask_shell(&self, what: impl FnOnce(u32) -> ToShell) {
        if let (Some(host), Some(shown)) = (&self.doors.host, &self.shown) {
            let _ = host.try_send(what(shown.window));
        }
    }
}

impl Host for Bar {
    type Act = Act;

    fn menus(&self) -> &Menus<Act> {
        &self.menus
    }

    fn menus_mut(&mut self) -> &mut Menus<Act> {
        &mut self.menus
    }

    fn fetch(&mut self, ticket: u64, id: String) {
        let _ = self.whom(&id).try_send(Ask::Open { ticket, id });
    }

    fn perform(&mut self, act: &Act, _: &mut Context<Self>) {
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

    fn said(&mut self, cx: &mut Context<Self>) {
        self.rearrange(cx);
    }

    fn stirred(&mut self) {
        self.look_around();
    }

    fn press(&mut self, p: Spot, main: bool, window: &mut Window, cx: &mut Context<Self>) {
        let was = self.menus.track.title().is_some();
        if main && !self.menus.up() {
            // A menu whose rows are known is laid out by the press itself.
            let (wide, tall) = below(window, cx);
            // Some space at the edges for the shadow.
            self.menus.track.set_room(rect(START, BAR + DROP, wide - 2.0 * START, tall - 4.0 * DROP));
        }
        let effect = self.menus.track.press(p);
        if main && !was && self.menus.track.title().is_none() {
            // Nothing there to press, so drag the window by it.
            if self.doors.host.is_none() {
                window.start_window_move();
            }
            return;
        }
        if self.menus.track.title().is_some() {
            // The popup of a menu still fading serves this one.
            self.menus.leaving = None;
            if main && !self.menus.up() {
                menu::open(below(window, cx), window, cx);
            }
        }
        self.apply(effect, cx);
    }

    fn scroll(&mut self, p: Spot, dy: f32, cx: &mut Context<Self>) {
        self.scrolled(p, dy, cx);
    }
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.look(cx);
        let width = f32::from(window.bounds().size.width);
        if width != self.width {
            self.width = width;
            self.lay_out();
        }
        let seen_out = self.menus.leaving.as_ref().filter(|l| l.look(Instant::now()).title).map(|l| l.menu.title);
        let open = self.menus.track.title().or(seen_out);
        let titles = self.menus.track.titles.iter().enumerate().map(|(i, t)| {
            let r = t.rect;
            let cell = div().absolute().left(px(r.x)).top(px(3.)).w(px(r.w)).h(px(r.h - 6.)).rounded(px(6.))
                .flex().items_center().justify_center().whitespace_nowrap()
                .when(open == Some(i), |d| d.bg(look.hot));
            let art = art::draw(&t.art, &self.pictures, &look);
            match i {
                1 if self.in_front().is_some() => cell.text_color(look.strong).child(
                    div().relative().child(t.label.clone())
                        .child(div().absolute().top_0().left(px(style::BOLDER)).child(t.label.clone())),
                ),
                _ if matches!(t.art, Art::Tray(_)) => cell.gap(px(style::GAP)).children(art).children((!t.label.is_empty()).then(|| t.label.clone())),
                _ => cell.gap(px(style::GAP)).children((!t.label.is_empty()).then(|| t.label.clone())).children(art),
            }
        }).collect::<Vec<_>>();
        div().size_full().relative().bg(look.fill).font(self.menus.font.clone())
            .text_size(px(style::TITLE_SIZE)).text_color(look.text)
            .children(titles)
            .child(listen(cx.entity(), 0.0, true))
    }
}
