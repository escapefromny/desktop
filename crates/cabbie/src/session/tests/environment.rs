//! The environment `cabbie serve` detected, through the session and the
//! real daemon: keymaps gated on `desktop`, `distro` and `desktop_version`
//! fire only when it matches, through reloads and runtime toggles, and
//! `Status()` reports it.

use cabbie_core::env::Environment;

use super::*;

/// One keymap per gate: Cmd-K on GNOME, Cmd-J on Ubuntu, Cmd-L on a
/// desktop version 49 or later.
fn gated() -> Vec<(String, String)> {
    vec![
        keymap("on gnome", "{ desktop = \"gnome\" }", "\"Cmd-K\" = \"F9\""),
        keymap(
            "on ubuntu",
            "{ distro = \"ubuntu\" }",
            "\"Cmd-J\" = \"F10\"",
        ),
        keymap(
            "on 49",
            "{ desktop_version = \">=49\" }",
            "\"Cmd-L\" = \"F11\"",
        ),
    ]
}

const GATES: [(&str, &str); 3] = [("K", "F9"), ("J", "F10"), ("L", "F11")];

fn env(desktop: &str, distro: &str, version: Option<u32>) -> Environment {
    Environment {
        desktop: desktop.into(),
        distro: distro.into(),
        desktop_version: version,
    }
}

fn gnome() -> Environment {
    env("gnome", "ubuntu", Some(49))
}

fn start(environment: Environment) -> Rig {
    Rig::start(Options {
        files: gated(),
        devices: kbd(),
        environment,
        ..Options::default()
    })
}

/// Which gates fire, as (key, whether its F-key came out).
fn fired(rig: &mut Rig) -> Vec<(&'static str, bool)> {
    GATES
        .iter()
        .map(|&(key, out)| (key, presses(&rig.cmd(key), out)))
        .collect()
}

fn all(on: bool) -> Vec<(&'static str, bool)> {
    GATES.iter().map(|&(key, _)| (key, on)).collect()
}

#[test]
fn gated_keymaps_fire_with_the_detected_environment() {
    let mut rig = start(gnome());
    assert_eq!(fired(&mut rig), all(true));
    assert_eq!(
        rig.status().engine.active_keymaps,
        ["on 49", "on gnome", "on ubuntu"],
        "in file order"
    );
}

#[test]
fn gated_keymaps_do_not_fire_with_a_blank_environment() {
    let mut rig = start(Environment::default());
    assert_eq!(fired(&mut rig), all(false));
    assert!(rig.status().engine.active_keymaps.is_empty());
}

#[test]
fn each_gate_tests_its_own_part() {
    let mut rig = start(env("kde", "fedora", Some(48)));
    assert_eq!(fired(&mut rig), all(false));
    drop(rig);
    let mut rig = start(env("gnome", "", None));
    assert_eq!(fired(&mut rig), [("K", true), ("J", false), ("L", false)]);
    drop(rig);
    let mut rig = start(env("", "ubuntu", Some(50)));
    assert_eq!(fired(&mut rig), [("K", false), ("J", true), ("L", true)]);
}

#[test]
fn status_reports_the_engines_environment() {
    let rig = start(gnome());
    let e = rig.status().engine;
    assert_eq!(
        (e.desktop.as_str(), e.distro.as_str(), e.desktop_version),
        ("gnome", "ubuntu", Some(49))
    );
    let rig = Rig::start(Options::default());
    let e = rig.status().engine;
    assert_eq!(
        (e.desktop.as_str(), e.distro.as_str(), e.desktop_version),
        ("", "", None)
    );
}

#[test]
fn the_environment_survives_a_reload_and_runtime_toggles() {
    let mut rig = start(gnome());
    let (rel, text) = keymap("other", "{}", "\"Cmd-U\" = \"F6\"");
    rig.dir.write(&format!("keys/{rel}"), &text);
    while !rig
        .status()
        .engine
        .active_keymaps
        .contains(&"other".to_owned())
    {
        rig.signals.next();
    }
    assert!(presses(&rig.cmd("U"), "F6"), "the reload applied");
    assert_eq!(fired(&mut rig), all(true), "after the reload");
    rig.call("SetFeature", &("user_a", false)).unwrap();
    rig.call(
        "SetSetting",
        &("multi_lang", zbus::zvariant::Value::from(true)),
    )
    .unwrap();
    assert_eq!(fired(&mut rig), all(true), "after the toggles");
    assert_eq!(rig.status().engine.desktop, "gnome");
}
