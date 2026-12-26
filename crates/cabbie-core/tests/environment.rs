//! The environment `when` tests (keys.md, Focus and context): what the
//! engine is given stays until it is given another, through a reload and
//! every runtime toggle.

mod common;

use std::sync::Arc;

use cabbie_config::{Config, Feature, Setting, SettingValue};
use cabbie_core::env::Environment;
use common::*;

const APP: &str = "org.gnome.Calculator";

fn gnome() -> Environment {
    Environment {
        desktop: "gnome".into(),
        distro: "ubuntu".into(),
        desktop_version: Some(49),
    }
}

/// Cmd-K is F9 on GNOME 49 under Ubuntu only.
fn cfg() -> Arc<Config> {
    let when = "{ desktop = \"gnome\", distro = \"ubuntu\", desktop_version = \">=49\" }";
    config(&[(
        "keymaps/t.toml",
        &keymap("gated", when, "\"Cmd-K\" = \"F9\""),
    )])
}

/// Whether Cmd-K comes out as F9.
fn fires(rig: &mut Rig) -> bool {
    rig.focus(APP).take_ev();
    rig.down(KBD, "LEFTMETA").tap("K").up(KBD, "LEFTMETA");
    rig.take_ev().iter().any(|e| e.starts_with("+F9"))
}

#[test]
fn the_engine_starts_blank_and_reports_what_it_was_given() {
    let mut rig = Rig::new(&cfg());
    assert_eq!(*rig.engine.environment(), Environment::default());
    assert!(!fires(&mut rig), "no gated keymap without an environment");
    rig.engine.set_environment(gnome());
    assert_eq!(*rig.engine.environment(), gnome());
    assert!(fires(&mut rig));
}

/// A change made to the engine, by name.
type Step = Box<dyn Fn(&mut Rig)>;

#[test]
fn the_environment_survives_a_reload_and_every_toggle() {
    let mut rig = Rig::new(&cfg());
    rig.engine.set_environment(gnome());
    let steps: Vec<(&str, Step)> = vec![
        ("set_config", Box::new(|r| r.engine.set_config(cfg()))),
        (
            "set_toggles",
            Box::new(|r| {
                let (f, s) = (r.engine.features(), *r.engine.settings());
                r.engine.set_toggles(f, s);
            }),
        ),
        (
            "set_feature",
            Box::new(|r| r.engine.set_feature(Feature::UserA, false)),
        ),
        (
            "set_setting",
            Box::new(|r| {
                r.engine
                    .set_setting(Setting::MultiLang, SettingValue::Bool(true))
                    .unwrap();
            }),
        ),
    ];
    for (name, step) in steps {
        step(&mut rig);
        assert_eq!(*rig.engine.environment(), gnome(), "{name}");
        assert!(fires(&mut rig), "{name}");
    }
}
