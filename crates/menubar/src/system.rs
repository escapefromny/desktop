//! The skull's menu, in macOS order, and what its items run.
use std::path::Path;

use crate::rows::{Act, Mark, Row};

/// Installed path of the EscapeFromNY Settings application.
pub const EFNY_SETTINGS_EXE: &str = "/usr/local/bin/efny-settings";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    About,
    Settings,
    EfnySettings,
    /// An index into `STORES`.
    AppCenter(usize),
    Sleep,
    Restart,
    ShutDown,
    Lock,
    LogOut,
    /// Under the clock.
    DateTime,
    /// Under the battery.
    Power,
    /// Under the volume.
    Sound,
    /// Under the network, one for each kind.
    Wifi,
    Network,
    Bluetooth,
}

/// The software stores, best first, and where their desktop files are.
const STORES: [(&str, &str); 2] = [
    ("snap-store_snap-store", "/var/lib/snapd/desktop/applications"),
    ("org.gnome.Software", "/usr/share/applications"),
];

pub fn store() -> Option<usize> {
    STORES.iter().position(|(id, dir)| Path::new(dir).join(format!("{id}.desktop")).is_file())
}

/// The real name in a passwd line, else the login name.
pub fn person(passwd: &str) -> &str {
    let mut fields = passwd.trim().split(':');
    let login = fields.next().unwrap_or_default();
    let real = fields.nth(3).and_then(|g| g.split(',').next()).unwrap_or_default().trim();
    if real.is_empty() { login } else { real }
}

pub fn rows(store: Option<usize>, person: &str) -> Vec<Row> {
    let item = |item, label: &str| Row::Item { label: label.into(), keys: String::new(), mark: Mark::None, act: Some(Act::System(item)) };
    let mut rows = vec![
        item(Item::About, "About This Computer"),
        Row::Separator,
        item(Item::Settings, "Settings…"),
        item(Item::EfnySettings, "EscapeFromNY Settings…"),
    ];
    rows.extend(store.map(|i| item(Item::AppCenter(i), "App Center…")));
    let out = if person.is_empty() { "Log Out…".to_string() } else { format!("Log Out {person}…") };
    rows.extend([
        Row::Separator,
        item(Item::Sleep, "Sleep"),
        item(Item::Restart, "Restart…"),
        item(Item::ShutDown, "Shut Down…"),
        Row::Separator,
        item(Item::Lock, "Lock Screen"),
        item(Item::LogOut, &out),
    ]);
    rows
}

/// The command for `item`. Those ending in "…" ask before doing anything.
pub fn command(item: Item) -> Vec<&'static str> {
    match item {
        Item::About => vec!["gnome-control-center", "system", "about"],
        Item::Settings => vec!["gnome-control-center"],
        Item::EfnySettings => vec![EFNY_SETTINGS_EXE],
        Item::AppCenter(i) => vec!["gtk-launch", STORES[i].0],
        Item::Sleep => vec!["systemctl", "suspend"],
        Item::Restart => vec!["gnome-session-quit", "--reboot"],
        Item::ShutDown => vec!["gnome-session-quit", "--power-off"],
        Item::Lock => vec!["busctl", "--user", "call", "org.gnome.ScreenSaver", "/org/gnome/ScreenSaver", "org.gnome.ScreenSaver", "Lock"],
        Item::LogOut => vec!["gnome-session-quit", "--logout"],
        Item::DateTime => vec!["gnome-control-center", "system", "datetime"],
        Item::Power => vec!["gnome-control-center", "power"],
        Item::Sound => vec!["gnome-control-center", "sound"],
        Item::Wifi => vec!["gnome-control-center", "wifi"],
        Item::Network => vec!["gnome-control-center", "network"],
        Item::Bluetooth => vec!["gnome-control-center", "bluetooth"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_person() {
        assert_eq!(person("tester:x:1000:1000:Brandon Sneed,,,:/home/tester:/bin/bash\n"), "Brandon Sneed");
        assert_eq!(person("tester:x:1000:1000:,,,:/home/tester:/bin/bash"), "tester");
        assert_eq!(person("tester:x:1000:1000::/home/tester:/bin/bash"), "tester");
        assert_eq!(person(""), "");
    }

    #[test]
    fn the_app_center_shows_only_when_there_is_one() {
        let labels = |store| rows(store, "Ann").iter().map(|r| r.label().to_string()).collect::<Vec<_>>();
        assert!(labels(Some(0)).contains(&"App Center…".to_string()) && !labels(None).contains(&"App Center…".to_string()));
        assert_eq!(labels(None).last().unwrap(), "Log Out Ann…");
        assert_eq!(rows(None, "").last().unwrap().label(), "Log Out…");
    }

    #[test]
    fn whatever_ends_the_session_asks_first() {
        for item in [Item::Restart, Item::ShutDown, Item::LogOut] {
            let c = command(item);
            assert_eq!(c[0], "gnome-session-quit");
            assert!(!c.iter().any(|a| a.contains("no-prompt") || a.contains("force")), "{c:?}");
        }
    }

    #[test]
    fn efny_settings_follows_gnome_settings_and_runs_installed_binary() {
        let items = rows(None, "Ann");
        let labels: Vec<&str> = items.iter().map(Row::label).collect();
        let settings_idx = labels.iter().position(|&l| l == "Settings…").unwrap();
        assert_eq!(labels[settings_idx + 1], "EscapeFromNY Settings…");
        assert!(matches!(
            &items[settings_idx + 1],
            Row::Item { act: Some(Act::System(Item::EfnySettings)), .. }
        ));
        assert_eq!(command(Item::EfnySettings), vec![EFNY_SETTINGS_EXE]);
        assert_eq!(EFNY_SETTINGS_EXE, "/usr/local/bin/efny-settings");
    }
}
