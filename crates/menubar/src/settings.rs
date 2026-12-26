//! The desktop settings the bar follows, and hearing that they changed.
//!
//! The desktop portal says so on the bus, whatever desktop it is.
use zbus::blocking::{Connection, MessageIterator};
use zbus::MatchRule;

use crate::clock::Clock;
use crate::log;
use crate::run::output;

const INTERFACE: &str = "org.gnome.desktop.interface";
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_SETTINGS: &str = "org.freedesktop.portal.Settings";

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub clock: Clock,
    /// GNOME's animations are on.
    pub animate: bool,
    /// The battery's percentage is on the bar.
    pub percent: bool,
    /// The interface font's family.
    pub font: String,
}

/// The interface font without its size: "'Adwaita Sans 11'" names Adwaita Sans.
fn family(setting: &str) -> &str {
    setting.trim_matches('\'').trim_end_matches(|c: char| c.is_ascii_digit() || c == '.').trim_end()
}

impl Settings {
    /// `get` gives a key as gsettings prints it; empty if there is none.
    fn from(get: impl Fn(&str) -> String, found: impl Fn(&str) -> String) -> Settings {
        // The font as fontconfig resolves it, which is what the shell draws
        // with: the one that is set may not be installed.
        let font = found(family(&get("font-name")));
        Settings {
            clock: Clock {
                twelve: get("clock-format") == "'12h'",
                date: get("clock-show-date") != "false",
                weekday: get("clock-show-weekday") == "true",
                seconds: get("clock-show-seconds") == "true",
            },
            animate: get("enable-animations") != "false",
            percent: get("show-battery-percentage") == "true",
            font: if font.is_empty() { "sans-serif".into() } else { font },
        }
    }

    pub fn read() -> Settings {
        Settings::from(|key| output(&["gsettings", "get", INTERFACE, key]), |font| output(&["fc-match", "-f", "%{family[0]}", font]))
    }
}

/// Calls `changed` on a thread of its own whenever one of them may have
/// changed, until it returns false.
pub fn watch(bus: Connection, changed: impl Fn() -> bool + Send + 'static) -> zbus::Result<()> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(PORTAL_SETTINGS)?
        .member("SettingChanged")?
        .path(PORTAL_PATH)?
        .arg(0, INTERFACE)?
        .build();
    let heard = MessageIterator::for_match_rule(rule, &bus, None)?;
    std::thread::spawn(move || {
        // It says nothing until it runs, and asking it anything starts it.
        let asked = bus.call_method(Some(PORTAL), PORTAL_PATH, Some(PORTAL_SETTINGS), "ReadOne", &(INTERFACE, "clock-format"));
        if let Err(e) = asked {
            log::line(format_args!("no desktop portal, so settings are only read at start: {e}"));
        }
        for message in heard {
            if message.is_err() || !changed() {
                return;
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_family_is_the_setting_without_its_size() {
        assert_eq!(family("'Adwaita Sans 11'"), "Adwaita Sans");
        assert_eq!(family("'Ubuntu Sans 10.5'"), "Ubuntu Sans");
        assert_eq!(family(""), "");
    }

    #[test]
    fn reads_what_gsettings_prints() {
        let get = |key: &str| match key {
            "clock-format" => "'12h'",
            "clock-show-weekday" | "show-battery-percentage" => "true",
            "clock-show-date" | "clock-show-seconds" | "enable-animations" => "false",
            "font-name" => "'Cantarell 11'",
            _ => panic!("{key}"),
        }.to_string();
        let s = Settings::from(get, |f| format!("{f} as found"));
        assert_eq!(s.clock, Clock { twelve: true, date: false, weekday: true, seconds: false });
        assert!(s.percent);
        assert_eq!((s.animate, s.font.as_str()), (false, "Cantarell as found"));
    }

    #[test]
    fn without_gsettings_it_still_has_a_clock() {
        let s = Settings::from(|_| String::new(), |_| String::new());
        assert_eq!(s.clock, Clock { twelve: false, date: true, weekday: false, seconds: false });
        assert!(!s.percent);
        assert_eq!((s.animate, s.font.as_str()), (true, "sans-serif"));
    }
}
