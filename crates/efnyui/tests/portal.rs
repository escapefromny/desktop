//! Hears how the desktop looks from a made-up portal, on a bus of its own.
#![cfg(target_os = "linux")]
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_channel::Receiver;
use efnyui::theme::{kde::Colors, portal, Own, Scheme, System, Theme};
use gpui::rgb;
use zbus::blocking::{connection::Builder, Connection};
use zbus::zvariant::{OwnedValue, Value};

#[path = "../../menubar/tests/common/mod.rs"]
mod common;
use common::{next, Bus};

const PATH: &str = "/org/freedesktop/portal/desktop";
const APPEARANCE: &str = "org.freedesktop.appearance";
const INTERFACE: &str = "org.gnome.desktop.interface";

type Settings = HashMap<String, HashMap<String, OwnedValue>>;

#[derive(Clone, Default)]
struct Portal(Arc<Mutex<Settings>>);

#[zbus::interface(name = "org.freedesktop.portal.Settings")]
impl Portal {
    /// Without any settings it is a portal that cannot answer yet.
    fn read_all(&self, namespaces: Vec<String>) -> zbus::fdo::Result<Settings> {
        let all = self.0.lock().unwrap();
        if all.is_empty() {
            return Err(zbus::fdo::Error::Failed("not yet".into()));
        }
        let asked = all.iter().filter(|(name, _)| namespaces.contains(name));
        Ok(asked.map(|(n, s)| (n.clone(), s.iter().map(|(k, v)| (k.clone(), v.try_clone().unwrap())).collect())).collect())
    }
}

/// A desktop, and what is heard of it.
struct Desktop {
    portal: Portal,
    bus: Connection,
    heard: Receiver<System>,
    /// Something for each time that GNOME's apps were asked about.
    asked: Receiver<()>,
    _daemon: Bus,
}

impl Desktop {
    fn new(plasma: bool, settings: &[(&str, &str, Value<'_>)]) -> Desktop {
        let daemon = Bus::new();
        let portal = Portal::default();
        let serve = || Builder::address(daemon.1.as_str())?.serve_at(PATH, portal.clone())?.name("org.freedesktop.portal.Desktop")?.build();
        let bus = serve().unwrap();
        let (tell, heard) = async_channel::unbounded();
        let (asks, asked) = async_channel::unbounded();
        let mine = daemon.connect();
        let desktop = Desktop { portal, bus, heard, asked, _daemon: daemon };
        settings.iter().for_each(|(n, k, v)| desktop.set(n, k, v));
        let apps = move || {
            let _ = asks.send_blocking(());
            None
        };
        std::thread::spawn(move || portal::listen(&mine, plasma, apps, |s| tell.send_blocking(s).is_ok(), |_| ()));
        desktop
    }

    fn set(&self, namespace: &str, key: &str, value: &Value<'_>) {
        let mut all = self.portal.0.lock().unwrap();
        all.entry(namespace.into()).or_default().insert(key.into(), value.try_to_owned().unwrap());
    }

    /// Says that a setting changed.
    fn say(&self, namespace: &str, key: &str) {
        self.bus.emit_signal(None::<&str>, PATH, "org.freedesktop.portal.Settings", "SettingChanged", &(namespace, key, Value::from(0u32))).unwrap();
    }
}

fn accent(r: f64, g: f64, b: f64) -> Value<'static> {
    Value::from((r, g, b))
}

#[test]
fn follows_gnome() {
    let d = Desktop::new(false, &[
        (APPEARANCE, "color-scheme", Value::from(1u32)),
        (APPEARANCE, "contrast", Value::from(0u32)),
        // Its blue, as precisely as GNOME says it.
        (APPEARANCE, "accent-color", accent((53.0_f32 / 255.0).into(), (132.0_f32 / 255.0).into(), (228.0_f32 / 255.0).into())),
    ]);
    let dark = System { scheme: Scheme::Dark, accent: Some(rgb(0x35_84E4)), contrast: false, own: None };
    assert_eq!(next(&d.heard), dark);
    // Light is 0, as GNOME has no word for it.
    d.set(APPEARANCE, "color-scheme", &Value::from(0u32));
    d.set(APPEARANCE, "contrast", &Value::from(1u32));
    d.say(APPEARANCE, "color-scheme");
    assert_eq!(next(&d.heard), System { scheme: Scheme::Light, contrast: true, ..dark });
}

#[test]
fn follows_kdes_scheme_which_only_says_its_name() {
    let d = Desktop::new(true, &[
        (APPEARANCE, "color-scheme", Value::from(2u32)),
        (APPEARANCE, "accent-color", accent(0.5, 0.0, 1.0)),
    ]);
    let fresh = next(&d.heard);
    assert_eq!(fresh.own, Some(Own::Kde(Colors::breeze(Scheme::Light))), "nothing is written down until a scheme is chosen");
    assert_eq!(Theme::of(&fresh).hot, rgb(0x80_00FF));
    d.set("org.kde.kdeglobals.Colors:Window", "BackgroundNormal", &Value::from("253,246,227"));
    d.say("org.kde.kdeglobals.General", "ColorScheme");
    assert_eq!(Theme::of(&next(&d.heard)).fill, rgb(0xFD_F6E3));
    assert!(d.asked.is_empty(), "it has its own");
}

#[test]
fn says_nothing_of_other_settings_or_if_nothing_is_different() {
    let d = Desktop::new(false, &[(APPEARANCE, "color-scheme", Value::from(1u32))]);
    next(&d.heard);
    // Were it to ask now, it would hear of this.
    d.set(APPEARANCE, "color-scheme", &Value::from(2u32));
    d.say(INTERFACE, "clock-format");
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(d.heard.is_empty());
    d.say(APPEARANCE, "color-scheme");
    next(&d.heard);
    d.say(APPEARANCE, "color-scheme");
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(d.heard.is_empty());
}

#[test]
fn an_accent_outside_its_range_is_none() {
    let d = Desktop::new(false, &[(APPEARANCE, "accent-color", accent(-1.0, -1.0, -1.0))]);
    assert_eq!(next(&d.heard), System::default());
}

#[test]
fn a_portal_that_cannot_answer_at_first_is_still_heard() {
    let d = Desktop::new(false, &[]);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(d.heard.is_empty());
    d.set(APPEARANCE, "color-scheme", &Value::from(2u32));
    d.say(APPEARANCE, "color-scheme");
    assert_eq!(next(&d.heard).scheme, Scheme::Light);
}

#[test]
fn asks_about_gnomes_apps_again_only_if_they_may_look_different() {
    let d = Desktop::new(false, &[(APPEARANCE, "color-scheme", Value::from(1u32)), (INTERFACE, "gtk-theme", Value::from("One"))]);
    next(&d.heard);
    assert_eq!(d.asked.len(), 1);
    // Said twice, as the portal's parts each do, and nothing is different.
    d.say(APPEARANCE, "color-scheme");
    d.say(INTERFACE, "gtk-theme");
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(d.asked.len(), 1);
    d.set(INTERFACE, "gtk-theme", &Value::from("Another"));
    d.say(INTERFACE, "gtk-theme");
    next(&d.heard);
    assert_eq!(d.asked.len(), 2);
}
