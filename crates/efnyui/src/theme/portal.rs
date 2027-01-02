//! Asks the desktop portal how the desktop looks, and hears when that changes.
//! GNOME, KDE and others all have one, and say most of it the same way; KDE's
//! also has the colours of its scheme.
use std::collections::HashMap;

use gpui::Rgba;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::OwnedValue;
use zbus::MatchRule;

use super::kde::{self, Colors};
use super::{adwaita, libadwaita, Own, Scheme, System};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
const APPEARANCE: &str = "org.freedesktop.appearance";
/// GNOME's own. libadwaita may go by the name of the theme as well.
const INTERFACE: &str = "org.gnome.desktop.interface";
const THEME: &str = "gtk-theme";
/// Before the name of a group in KDE's settings.
const KDE: &str = "org.kde.kdeglobals.";

/// Settings by namespace and key.
type Settings = HashMap<String, HashMap<String, OwnedValue>>;

/// `org.freedesktop.appearance`'s accent: three parts from 0 to 1. Anything
/// outside that means there is none.
fn accent(value: &OwnedValue) -> Option<Rgba> {
    let (r, g, b): (f64, f64, f64) = value.try_clone().ok()?.try_into().ok()?;
    let fits = [r, g, b].iter().all(|part| (0.0..=1.0).contains(part));
    // Rounded to what a screen has, so that it is the colour that was set.
    let part = |v: f64| (v * 255.0).round() as f32 / 255.0;
    fits.then(|| Rgba { r: part(r), g: part(g), b: part(b), a: 1.0 })
}

/// What `settings` say. `plasma`: the desktop is KDE's, whether or not it has
/// written its colours down.
fn system(settings: &Settings, plasma: bool) -> System {
    let appearance = |key: &str| settings.get(APPEARANCE).and_then(|s| s.get(key));
    let number = |key| appearance(key).and_then(|v| u32::try_from(v).ok());
    // 1 is dark and 2 light. 0 is no preference, which is how GNOME says light.
    let scheme = match number("color-scheme") {
        None => Scheme::default(),
        Some(1) => Scheme::Dark,
        Some(_) => Scheme::Light,
    };
    let entry = |group: &str, key: &str| {
        let value = settings.get(&format!("{KDE}{group}"))?.get(key)?;
        <&str>::try_from(value).ok().map(String::from)
    };
    let written = [kde::WINDOW, kde::VIEW, kde::SELECTION].iter().any(|g| settings.contains_key(&format!("{KDE}{g}")));
    System {
        scheme,
        accent: appearance("accent-color").and_then(accent),
        contrast: number("contrast") == Some(1),
        own: (plasma || written).then(|| Own::Kde(Colors::read(scheme, entry))),
    }
}

/// How it looks, and the theme's name.
fn ask(bus: &Connection, plasma: bool) -> zbus::Result<(System, Option<String>)> {
    let wanted = [APPEARANCE.to_string(), INTERFACE.to_string(), format!("{KDE}{}", kde::WINDOW), format!("{KDE}{}", kde::VIEW), format!("{KDE}{}", kde::SELECTION)];
    let reply = bus.call_method(Some(PORTAL), PATH, Some(SETTINGS), "ReadAll", &(&wanted[..],))?;
    let settings = reply.body().deserialize::<Settings>()?;
    let theme = settings.get(INTERFACE).and_then(|s| s.get(THEME)).and_then(|v| <&str>::try_from(v).ok()).map(String::from);
    Ok((system(&settings, plasma), theme))
}

/// Gives `tell` how the desktop on `bus` looks, and again whenever that is
/// different, until it returns false or the bus is gone. `apps` says what
/// GNOME's apps are drawn in, and is asked when that may be something else.
pub fn listen(
    bus: &Connection,
    plasma: bool,
    apps: impl Fn() -> Option<adwaita::Colors>,
    tell: impl Fn(System) -> bool,
    log: fn(std::fmt::Arguments<'_>),
) -> zbus::Result<()> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(SETTINGS)?
        .member("SettingChanged")?
        .path(PATH)?
        .build();
    // Before asking, so that nothing is missed in between.
    let heard = MessageIterator::for_match_rule(rule, bus, None)?;
    let mut last = None;
    // True if there is still someone to tell.
    let mut look = || match ask(bus, plasma) {
        Ok(now) if last.as_ref() != Some(&now) => {
            let mut system = now.0;
            last = Some(now);
            system.own = system.own.or_else(|| apps().map(Own::Adwaita));
            tell(system)
        }
        Ok(_) => true,
        Err(e) => {
            log(format_args!("the desktop portal does not say how the desktop looks: {e}"));
            true
        }
    };
    if !look() {
        return Ok(());
    }
    for message in heard {
        let message = message?;
        let body = message.body();
        let Ok((namespace, key, _)) = body.deserialize::<(&str, &str, zbus::zvariant::Value<'_>)>() else { continue };
        // KDE says only that the scheme is another, not each of its colours,
        // so all of it is asked for again.
        let theirs = namespace == APPEARANCE || namespace.starts_with(KDE) || (namespace == INTERFACE && key == THEME);
        if theirs && !look() {
            break;
        }
    }
    Ok(())
}

/// [`listen`], on the desktop this runs in.
pub(super) fn follow(tell: impl Fn(System) -> bool, log: fn(std::fmt::Arguments<'_>)) {
    let plasma = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|d| d == "KDE"));
    if let Err(e) = Connection::session().and_then(|bus| listen(&bus, plasma, || libadwaita::ask(log), tell, log)) {
        log(format_args!("no longer hears how the desktop looks: {e}"));
    }
}
