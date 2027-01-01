//! What the bar hears: the app in front, its menus, and what changes on the
//! computer.
use std::time::Duration;

use gpui::{px, size, Context, Rgba, Window};

use efnyui::menu::host::Host;

use super::Bar;
use crate::bluetooth::Bluetooth;
use crate::bus::News;
use efnyui::geometry::Spot;
use crate::host::{Said, ToShell};
use crate::{log, logo};
use crate::net::Net;
use crate::power::Power;
use crate::prefs::Prefs;
use crate::rows::{self, Act, App, Row};
use crate::settings::Settings;
use crate::slider;
use crate::sound::{self, Sound};
use crate::track::{Art, Track};
use crate::tray::TrayItem;
use crate::ui::style;
use crate::wifi::Wish;

/// How long nobody has the focus before the last app's menus go.
const NOBODY: Duration = Duration::from_millis(500);

impl Bar {
    pub fn power(&mut self, power: Power, cx: &mut Context<Self>) {
        self.power = power;
        self.rearrange(cx);
    }

    pub fn tray(&mut self, tray: Vec<TrayItem>, cx: &mut Context<Self>) {
        self.tray = tray;
        self.keep_pictures(cx);
        self.rearrange(cx);
    }

    /// Makes those pictures that are to be drawn.
    pub(super) fn keep_pictures(&mut self, cx: &mut Context<Self>) {
        self.pictures.keep(self.tray.iter().filter_map(|t| t.icon.as_ref()).chain(&self.logo), cx);
    }

    pub fn sound(&mut self, sound: Option<Sound>, cx: &mut Context<Self>) {
        self.sound = sound;
        self.rearrange(cx);
    }

    pub fn net(&mut self, net: Net, cx: &mut Context<Self>) {
        // It is told again and again, and is mostly the same.
        if self.net != net {
            self.net = net;
            self.rearrange(cx);
        }
    }

    pub fn bluetooth(&mut self, bluetooth: Option<Bluetooth>, cx: &mut Context<Self>) {
        if self.bluetooth != bluetooth {
            self.bluetooth = bluetooth;
            self.rearrange(cx);
        }
    }

    /// Looks for networks each time their menu opens.
    pub(super) fn look_around(&mut self) {
        let open = self.menus.track.title().is_some_and(|i| matches!(self.menus.track.titles[i].art, Art::Net(_)));
        if open && !self.scanned {
            let _ = self.doors.wifi.try_send(Wish::Scan);
        }
        self.scanned = open;
    }

    /// Scrolling over the speaker turns the volume without opening anything.
    pub(super) fn scrolled(&mut self, p: Spot, dy: f32, cx: &mut Context<Self>) {
        let over = self.menus.track.title_at(p).map(|i| &self.menus.track.titles[i].art);
        if let (None, Some(Art::Sound(_)), Some(sound)) = (self.menus.track.title(), over, &self.sound) {
            let level = slider::scrolled(sound.level.min(1.0), dy);
            self.perform(&Act::Sound(sound::Wish::Level(level)), cx);
            self.rearrange(cx);
        }
    }

    /// Lays the bar out again. An open menu goes if titles came or went, as
    /// it would be under another one.
    pub(super) fn rearrange(&mut self, cx: &mut Context<Self>) {
        let before = self.menus.track.titles.len();
        self.lay_out();
        if self.menus.track.title().is_some() && self.menus.track.titles.len() != before {
            self.menus.track.close();
            self.dismiss(cx);
        }
        self.menus.track.renew();
        cx.notify();
    }

    /// Settings changed, or may have.
    pub fn follow(&mut self, settings: Settings, cx: &mut Context<Self>) {
        if settings == self.settings {
            return;
        }
        log::line(format_args!("following {settings:?}"));
        if settings.font != self.settings.font {
            self.menus.font = gpui::font(settings.font.clone());
            let ruler = |size| style::ruler(self.text.clone(), self.menus.font.clone(), size);
            self.menus.track.set_rulers(ruler(style::MENU_SIZE), ruler(style::KEYS_SIZE));
        }
        self.menus.animate = settings.animate;
        self.settings = settings;
        if !self.tell_time() {
            self.lay_out();
        }
        self.keep_time(cx);
        cx.notify();
    }

    /// EscapeFromNY bar preferences changed, or may have.
    pub fn follow_prefs(&mut self, prefs: Prefs, cx: &mut Context<Self>) {
        if prefs == self.prefs {
            return;
        }
        log::line(format_args!("following {prefs:?}"));
        let logo_changed = prefs.logo != self.prefs.logo;
        let icons_changed = prefs.hidden_icons != self.prefs.hidden_icons;
        self.prefs = prefs;
        if logo_changed {
            self.logo = logo::load(self.prefs.logo.as_deref());
            self.keep_pictures(cx);
        }
        if icons_changed || logo_changed {
            let before = super::titles::title_kinds(&self.menus.track.titles);
            self.lay_out();
            let after = super::titles::title_kinds(&self.menus.track.titles);
            if super::titles::should_close_menu(&before, &after, self.menus.track.title().is_some()) {
                self.menus.track.close();
                self.dismiss(cx);
            }
            self.menus.track.renew();
        }
        cx.notify();
    }

    /// The shell said something.
    pub fn told(&mut self, said: Said, window: &mut Window, cx: &mut Context<Self>) {
        match said {
            Said::Screen(screen) => {
                // Its menus are laid out for another one.
                self.menus.track.close();
                self.dismiss(cx);
                window.resize(size(px(screen.width), px(style::BAR)));
                cx.notify();
            }
            Said::Window(id, facts) => {
                self.focused = (id, facts);
                if id == 0 {
                    self.leave_app(cx);
                }
            }
            Said::Overview(shown) => {
                if shown != self.overview {
                    self.overview = shown;
                    self.menus.track.close();
                    self.dismiss(cx);
                    self.rearrange(cx);
                }
            }
            Said::Backdrop([r, g, b]) => {
                let part = |v: u8| f32::from(v) / 255.0;
                self.behind = Some(Rgba { r: part(r), g: part(g), b: part(b), a: 1.0 });
                cx.notify();
            }
            Said::End => cx.quit(),
        }
    }

    /// No window has the focus. If that is still so in a moment, there is no
    /// app to show: between two windows, or a menu and its app, it is not.
    fn leave_app(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |bar, cx| {
            cx.background_executor().timer(NOBODY).await;
            let _ = bar.update(cx, |bar, cx| {
                if bar.focused.0 == 0 && bar.shown.is_some() && bar.menus.track.title().is_none() {
                    bar.shown = None;
                    bar.rearrange(cx);
                }
            });
        })
        .detach();
    }

    /// The app that is shown, and how its window is.
    pub(super) fn app(&self) -> App<'_> {
        let (window, name) = self.shown.as_ref().map_or((0, ""), |s| (s.window, &s.reply.app_name));
        let facts = self.focused.1.as_ref().filter(|_| self.focused.0 == window);
        App { name, hosted: self.doors.host.is_some().then_some(facts) }
    }

    pub fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        match news {
            News::Shown(shown) => {
                if self.shown.as_ref() == Some(&shown) {
                    return;
                }
                let labels = |t: &Track| t.titles.iter().map(|t| t.label.clone()).collect::<Vec<_>>();
                let (window, before) = (self.shown.as_ref().map(|s| s.window), labels(&self.menus.track));
                let same = window == Some(shown.window);
                self.shown = Some(shown);
                self.lay_out();
                // An open menu survives only if the bar around it did not change.
                if self.menus.track.title().is_some() && !(same && before == labels(&self.menus.track)) {
                    self.menus.track.close();
                    self.dismiss(cx);
                }
                cx.notify();
            }
            News::Keys { window, keys } => match &self.doors.host {
                Some(host) => drop(host.try_send(ToShell::Keys { window, keys })),
                None => log::line(format_args!("it is only done by its keys {keys}, which take a shell to press")),
            },
            News::Items { ticket, items } => {
                // A late answer has another ticket, and `fill` drops it.
                let rows = items.map(|items| rows::rows(self.menus.track.asked(), self.app(), &items));
                let rows = rows.unwrap_or_else(|| vec![Row::note("Not Available")]);
                if self.menus.track.fill(ticket, rows) {
                    cx.notify();
                }
            }
        }
    }
}
