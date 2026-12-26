//! The reverse lookup reads the live engine and never changes it: what
//! `Engine::reverse_live` copies, and an engine asked goes on exactly as
//! one never asked.

mod reverse_common;

use cabbie_config::KbType;
use cabbie_core::reverse::{display_chords, producers};
use cabbie_core::{DeviceId, KeyValue, Output};
use reverse_common::*;

#[test]
fn reverse_live_copies_the_engine() {
    let mut e = engine();
    e.set_environment(ubuntu_gnome());
    e.set_locks(true, false);
    e.set_ibus_running(false);
    focus(&mut e, "firefox");
    let l = live(&e);
    assert!(l.enabled && l.screen_focus && !l.ibus);
    assert_eq!(l.env, ubuntu_gnome());
    assert_eq!((l.numlock, l.capslock), (Some(true), Some(false)));
    assert_eq!(l.focus_wm_class, "firefox");
    assert_eq!(l.features, e.features());
    assert_eq!(l.settings, *e.settings());
    assert_eq!(l.state, e.state());
    assert_eq!(l.keyboard.as_ref().unwrap().detected, Some(KbType::Apple));
    assert_eq!(l.keyboard.as_ref().unwrap().name, "test keyboard");
    assert!(std::sync::Arc::ptr_eq(&l.config, e.config()));
    assert!(e.reverse_live(None).keyboard.is_none());
    assert!(e.reverse_live(Some(DeviceId(99))).keyboard.is_none());
}

/// Everything about an engine the lookup could have changed.
fn observe(e: &cabbie_core::Engine) -> String {
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {} {:?}",
        e.focus(),
        e.context(),
        e.state(),
        e.locks(),
        e.features(),
        e.settings(),
        e.environment(),
        e.last_device(),
        e.output_down().collect::<Vec<_>>(),
        e.context_evaluations(),
        e.context_report(),
    )
}

#[test]
fn the_lookup_never_changes_the_live_engine() {
    let key = |n: &str| cabbie_config::Key::from_name(n).unwrap();
    let mut e = engine();
    let mut twin = engine();
    for engine in [&mut e, &mut twin] {
        focus(engine, "org.gnome.Nautilus");
        // Cmd held down, mid-chord, while the lookup runs.
        engine.key(
            KBD,
            key("LEFTMETA"),
            KeyValue::Press,
            &mut Output::default(),
        );
    }
    let before = observe(&e);
    let live = live(&e);
    for app in [
        "kitty",
        "firefox",
        "org.gnome.Nautilus",
        "org.remmina.Remmina",
    ] {
        display_chords(
            &live,
            app,
            app,
            &["<Primary>w", "F2", "Return", "<Primary>f"],
        );
        producers(&live, app, app, "<Primary>c");
    }
    assert_eq!(observe(&e), before);
    // And it goes on exactly as an engine never asked.
    let mut out_e = Output::default();
    let mut out_t = Output::default();
    for (engine, out) in [(&mut e, &mut out_e), (&mut twin, &mut out_t)] {
        for (k, v) in [
            ("F", KeyValue::Press),
            ("F", KeyValue::Release),
            ("LEFTMETA", KeyValue::Release),
            ("ENTER", KeyValue::Press),
            ("ENTER", KeyValue::Release),
        ] {
            engine.key(KBD, key(k), v, out);
        }
    }
    assert_eq!(out_e.events(), out_t.events());
    assert_eq!(observe(&e), observe(&twin));
}
