//! What is on the bar and where: the skull and the app's menus from the left,
//! the tray, the battery and the clock on the right.
use gpui::Context;
use jiff::Zoned;

use super::{art, Bar};
use crate::calendar::Month;
use crate::focus::Shown;
use crate::geometry::rect;
use crate::head::Head;
use crate::rows::{self, Act, Mark, Row, Source};
use crate::system;
use crate::track::{Art, Title};
use crate::ui::style::{self, BAR, GAP, PAD, START};
use crate::wire::Kind;

impl Bar {
    /// Reads the clock; true if it shows something new.
    pub(super) fn tell_time(&mut self) -> bool {
        let time = self.settings.clock.text(&Zoned::now());
        let new = time != self.time;
        if new {
            self.time = time;
            self.lay_out();
        }
        new
    }

    /// Starts the clock, in place of one that was going.
    pub(super) fn keep_time(&mut self, cx: &mut Context<Self>) {
        let clock = self.settings.clock;
        self.ticking = cx.spawn(async move |bar, cx| {
            loop {
                cx.background_executor().timer(clock.wait(&Zoned::now())).await;
                let told = bar.update(cx, |bar, cx| {
                    if bar.tell_time() {
                        cx.notify();
                    }
                });
                if told.is_err() {
                    return;
                }
            }
        });
    }

    /// What goes on the right, from the left.
    fn right(&self) -> Vec<(String, Art, Source)> {
        let battery = self.power.battery.map(|b| {
            let label = if self.settings.percent { format!("{}%", b.percent) } else { String::new() };
            (label, Art::Battery(b), Source::Rows(self.power.rows()))
        });
        let month = Head::Calendar(Month::new(Zoned::now().date(), self.week_start));
        let settings = Row::Item {
            label: "Date & Time Settings…".into(), keys: String::new(), mark: Mark::None, act: Some(Act::System(system::Item::DateTime)),
        };
        let clock = (self.time.clone(), Art::None, Source::Headed(month, vec![Row::Separator, settings]));
        let tray = self.tray.iter().map(|t| {
            let art = t.icon.clone().map_or(Art::None, Art::Tray);
            // Something has to be there to click on.
            let label = if t.icon.is_none() && t.label.is_empty() { &t.title } else { &t.label };
            (label.clone(), art, t.source.clone())
        });
        let sound = self.sound.as_ref().map(|s| (String::new(), Art::Sound(s.waves()), s.menu()));
        let net = self.net.sign().map(|sign| (String::new(), Art::Net(sign), Source::Rows(self.net.rows())));
        let bluetooth = self.bluetooth.as_ref().map(|b| (String::new(), Art::Bluetooth(b.sign()), Source::Rows(b.rows())));
        tray.chain(bluetooth).chain(net).chain(sound).chain(battery).chain([clock]).collect()
    }

    /// The app whose menus are on the bar: none in the overview.
    pub(super) fn in_front(&self) -> Option<&Shown> {
        self.shown.as_ref().filter(|_| !self.overview)
    }

    /// The skull, the app's name and its menus, then the right side.
    pub(super) fn lay_out(&mut self) {
        let mut titles = vec![(String::new(), art::width(&Art::Skull), self.system.clone())];
        if let Some(shown) = self.in_front() {
            let app = &shown.reply.app_name;
            let plain = style::ruler(self.text.clone(), self.font.clone(), style::TITLE_SIZE);
            for (i, item) in shown.reply.items.iter().filter(|i| i.kind == Kind::Submenu).enumerate() {
                // The first is the AppName menu.
                let (label, wide) = if i == 0 { (app, plain(app) + style::BOLDER) } else { (&item.label, plain(&item.label)) };
                titles.push((label.clone(), wide, rows::source(&item.submenu_id, self.app(), item)));
            }
        }
        let mut x = START;
        self.track.titles = titles.into_iter().map(|(label, wide, source)| {
            let w = wide.ceil() + 2.0 * PAD;
            x += w;
            let art = if label.is_empty() { Art::Skull } else { Art::None };
            Title { label, art, rect: rect(x - w, 0.0, w, BAR), source }
        }).collect();
        let plain = style::ruler(self.text.clone(), self.font.clone(), style::TITLE_SIZE);
        let right: Vec<_> = self.right().into_iter().map(|(label, art, source)| {
            let gap = if label.is_empty() || art == Art::None { 0.0 } else { GAP };
            (plain(&label).ceil() + gap + art::width(&art) + 2.0 * PAD, label, art, source)
        }).collect();
        let mut x = self.width - START - right.iter().map(|r| r.0).sum::<f32>();
        for (w, label, art, source) in right {
            self.track.titles.push(Title { label, art, rect: rect(x, 0.0, w, BAR), source });
            x += w;
        }
    }
}
