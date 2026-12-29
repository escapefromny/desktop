//! What is on the bar and where: the skull and the app's menus from the left,
//! the tray, the battery and the clock on the right.
use std::mem::{discriminant, Discriminant};

use gpui::Context;
use jiff::civil::Weekday;
use jiff::Zoned;

use super::{art, Bar};
use crate::bluetooth::Bluetooth;
use crate::calendar::Month;
use crate::focus::Shown;
use efnyui::geometry::rect;
use crate::head::Head;
use crate::net::Net;
use crate::power::Power;
use crate::prefs::{Prefs, StatusIcon};
use crate::rows::{self, Act, Mark, Row, Source};
use crate::sound::Sound;
use crate::system;
use crate::track::{Art, Title};
use crate::tray::TrayItem;
use crate::ui::style::{self, BAR, GAP, PAD, START};
use crate::wire::Kind;

pub(super) type TitleKind = (String, Discriminant<Art>);

/// Non-geometry identity of each title on the bar, for detecting when titles
/// appear, disappear, or swap places while a menu is open.
pub(super) fn title_kinds(titles: &[Title]) -> Vec<TitleKind> {
    titles.iter().map(|t| (t.label.clone(), discriminant(&t.art))).collect()
}

pub(super) fn should_close_menu(before: &[TitleKind], after: &[TitleKind], has_open_menu: bool) -> bool {
    has_open_menu && before != after
}

/// Builds the right-side bar items, omitting any built-in status icons hidden
/// by `prefs`.
#[allow(clippy::too_many_arguments)]
fn right_items(
    prefs: &Prefs,
    percent: bool,
    time: &str,
    week_start: Weekday,
    power: &Power,
    tray: &[TrayItem],
    sound: Option<&Sound>,
    net: &Net,
    bluetooth: Option<&Bluetooth>,
) -> Vec<(String, Art, Source)> {
    let battery = (!prefs.is_hidden(StatusIcon::Battery)).then_some(power.battery).flatten().map(|b| {
        let label = if percent { format!("{}%", b.percent) } else { String::new() };
        (label, Art::Battery(b), Source::Rows(power.rows()))
    });
    let month = Head::Calendar(Month::new(Zoned::now().date(), week_start));
    let settings = Row::Item {
        label: "Date & Time Settings…".into(), keys: String::new(), mark: Mark::None, act: Some(Act::System(system::Item::DateTime)),
    };
    let clock = (time.to_string(), Art::None, Source::Headed(month, vec![Row::Separator, settings]));
    let tray = (!prefs.is_hidden(StatusIcon::Tray)).then(|| {
        tray.iter().map(|t| {
            let art = t.icon.clone().map_or(Art::None, Art::Tray);
            // Something has to be there to click on.
            let label = if t.icon.is_none() && t.label.is_empty() { &t.title } else { &t.label };
            (label.clone(), art, t.source.clone())
        })
    }).into_iter().flatten();
    let sound = (!prefs.is_hidden(StatusIcon::Volume)).then_some(sound).flatten().map(|s| (String::new(), Art::Sound(s.waves()), s.menu()));
    let net = (!prefs.is_hidden(StatusIcon::Wifi)).then(|| net.sign()).flatten().map(|sign| (String::new(), Art::Net(sign), Source::Rows(net.rows())));
    let bluetooth = (!prefs.is_hidden(StatusIcon::Bluetooth))
        .then_some(bluetooth)
        .flatten()
        .map(|b| (String::new(), Art::Bluetooth(b.sign()), Source::Rows(b.rows())));
    tray.chain(bluetooth).chain(net).chain(sound).chain(battery).chain([clock]).collect()
}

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
        right_items(
            &self.prefs,
            self.settings.percent,
            &self.time,
            self.week_start,
            &self.power,
            &self.tray,
            self.sound.as_ref(),
            &self.net,
            self.bluetooth.as_ref(),
        )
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
            let plain = style::ruler(self.text.clone(), self.menus.font.clone(), style::TITLE_SIZE);
            for (i, item) in shown.reply.items.iter().filter(|i| i.kind == Kind::Submenu).enumerate() {
                // The first is the AppName menu.
                let (label, wide) = if i == 0 { (app, plain(app) + style::BOLDER) } else { (&item.label, plain(&item.label)) };
                titles.push((label.clone(), wide, rows::source(&item.submenu_id, self.app(), item)));
            }
        }
        let mut x = START;
        self.menus.track.titles = titles.into_iter().map(|(label, wide, source)| {
            let w = wide.ceil() + 2.0 * PAD;
            x += w;
            let art = match &self.logo {
                _ if !label.is_empty() => Art::None,
                Some(logo) => Art::Logo(logo.clone()),
                None => Art::Skull,
            };
            Title { label, art, rect: rect(x - w, 0.0, w, BAR), source }
        }).collect();
        let plain = style::ruler(self.text.clone(), self.menus.font.clone(), style::TITLE_SIZE);
        let right: Vec<_> = self.right().into_iter().map(|(label, art, source)| {
            let gap = if label.is_empty() || art == Art::None { 0.0 } else { GAP };
            (plain(&label).ceil() + gap + art::width(&art) + 2.0 * PAD, label, art, source)
        }).collect();
        let mut x = self.width - START - right.iter().map(|r| r.0).sum::<f32>();
        for (w, label, art, source) in right {
            self.menus.track.titles.push(Title { label, art, rect: rect(x, 0.0, w, BAR), source });
            x += w;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use super::*;
    use crate::net::Wired;
    use crate::power::{Battery, State};
    use crate::tray::picture::{Picture, SIDE};

    fn sample_state() -> (Power, Vec<TrayItem>, Sound, Net, Bluetooth) {
        let power = Power {
            battery: Some(Battery { percent: 80, state: State::Discharging, left: 0 }),
            ..Power::default()
        };
        let picture = Arc::new(Picture(vec![255; (SIDE * SIDE * 4) as usize]));
        let tray = vec![
            TrayItem { title: "AppIcon".into(), label: String::new(), icon: Some(picture), source: Source::Rows(vec![]) },
            TrayItem { title: "TextOnly".into(), label: String::new(), icon: None, source: Source::Rows(vec![]) },
        ];
        let sound = Sound { level: 0.5, muted: false, outputs: vec![] };
        let net = Net { wired: Some(Wired::Up { internet: true }), wifi: None, by_cable: true };
        let bluetooth = Bluetooth { on: true, ..Bluetooth::default() };
        (power, tray, sound, net, bluetooth)
    }

    fn collect(prefs: &Prefs) -> Vec<(String, Art)> {
        let (power, tray, sound, net, bluetooth) = sample_state();
        right_items(prefs, false, "12:00", Weekday::Sunday, &power, &tray, Some(&sound), &net, Some(&bluetooth))
            .into_iter()
            .map(|(label, art, _)| (label, art))
            .collect()
    }

    #[test]
    fn hides_each_builtin_status_icon_individually_and_keeps_clock() {
        let visible = collect(&Prefs::default());
        assert_eq!(visible.len(), 7, "2 tray + bluetooth + net + sound + battery + clock");

        for (icon, pred) in [
            (StatusIcon::Battery, (|(_, art): &(String, Art)| matches!(art, Art::Battery(_))) as fn(&(String, Art)) -> bool),
            (StatusIcon::Volume, |(_, art)| matches!(art, Art::Sound(_))),
            (StatusIcon::Wifi, |(_, art)| matches!(art, Art::Net(_))),
            (StatusIcon::Bluetooth, |(_, art)| matches!(art, Art::Bluetooth(_))),
            (StatusIcon::Tray, |(label, art)| matches!(art, Art::Tray(_)) || label == "TextOnly"),
        ] {
            let prefs = Prefs { hidden_icons: BTreeSet::from([icon]), ..Prefs::default() };
            let items = collect(&prefs);
            assert!(!items.iter().any(pred), "{icon:?} must be omitted when hidden");
            assert_eq!(items.last().unwrap().0, "12:00", "clock stays visible");
        }

        let all_hidden = Prefs {
            hidden_icons: BTreeSet::from([
                StatusIcon::Battery,
                StatusIcon::Volume,
                StatusIcon::Wifi,
                StatusIcon::Bluetooth,
                StatusIcon::Tray,
            ]),
            ..Prefs::default()
        };
        let only_clock = collect(&all_hidden);
        assert_eq!(only_clock.len(), 1);
        assert_eq!(only_clock[0].0, "12:00");
    }

    #[test]
    fn menu_closes_when_titles_change_or_swap_while_open() {
        let title = |label: &str, art: Art| Title {
            label: label.into(),
            art,
            rect: rect(0.0, 0.0, 20.0, BAR),
            source: Source::Rows(vec![]),
        };
        let bat = Art::Battery(Battery { percent: 80, state: State::Discharging, left: 0 });
        let vol = Art::Sound(Some(2));

        let before = title_kinds(&[title("", Art::Skull), title("", bat.clone()), title("12:00", Art::None)]);
        let hidden = title_kinds(&[title("", Art::Skull), title("12:00", Art::None)]);
        let swapped = title_kinds(&[title("", Art::Skull), title("", vol), title("12:00", Art::None)]);

        assert!(should_close_menu(&before, &hidden, true));
        assert!(should_close_menu(&before, &swapped, true), "same count but swapped icon must still close");
        assert!(!should_close_menu(&before, &before, true), "unchanged titles leave open menu alone");
        assert!(!should_close_menu(&before, &hidden, false), "no open menu means nothing to close");
    }
}
