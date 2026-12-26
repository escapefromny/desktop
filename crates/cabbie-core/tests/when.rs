//! Every `when` key selecting a keymap in the engine, context resolution,
//! and the proof that focus-dependent parts run once per change, not per
//! key.

mod common;

use cabbie_config::{Feature, Focus, KbType, Setting, SettingValue};
use cabbie_core::env::Environment;
use cabbie_core::probe::Keyboard;
use common::*;

const APP: &str = "org.gnome.Calculator";

/// Whether a keymap with `when` turns Cmd-K into F9 in `app`, after
/// `setup`.
fn fires(when: &str, app: &str, setup: impl FnOnce(&mut cabbie_core::probe::Scenario)) -> bool {
    let settings = "[state.flag]\ndefault = false\n[state.dk]\ndefault = \"\"\n";
    let cfg = config(&[
        ("groups.toml", GROUPS),
        ("settings.toml", settings),
        ("keymaps/t.toml", &keymap("t", when, "\"Cmd-K\" = \"F9\"")),
    ]);
    let out = probe_with(&cfg, app, &["Cmd-K"], setup).steps[0]
        .output
        .clone();
    match out.as_slice() {
        [o] if o == "F9" => true,
        [o] if o == "Ctrl-K" || o == "K" => false,
        other => panic!("unexpected output {other:?}"),
    }
}

fn plain(when: &str, app: &str) -> bool {
    fires(when, app, |_| {})
}

#[test]
fn app_and_not_app() {
    assert!(plain("{ app = \"@filemanagers\" }", "org.gnome.Nautilus"));
    assert!(!plain("{ app = \"@filemanagers\" }", APP));
    assert!(plain("{ not_app = \"@filemanagers\" }", APP));
    assert!(!plain(
        "{ not_app = \"@filemanagers\" }",
        "org.gnome.Nautilus"
    ));
}

#[test]
fn title_and_not_title() {
    let titled = |when: &str, title: &str| fires(when, APP, |s| s.focus.title = title.into());
    assert!(titled("{ title = \"Write:.*\" }", "Write: hello"));
    assert!(!titled("{ title = \"Write:.*\" }", "Inbox"));
    assert!(titled("{ not_title = \"Write:.*\" }", "Inbox"));
    assert!(!titled("{ not_title = \"Write:.*\" }", "Write: x"));
}

#[test]
fn device_and_not_device() {
    let on = |when: &str, dev: &str| fires(when, APP, |s| s.device = dev.into());
    assert!(on("{ device = \"Apple.*\" }", "Apple Magic Keyboard"));
    assert!(!on("{ device = \"Apple.*\" }", "Logitech K120"));
    assert!(on("{ not_device = \"Apple.*\" }", "Logitech K120"));
    assert!(!on("{ not_device = \"Apple.*\" }", "Apple Magic Keyboard"));
}

#[test]
fn kbtype_and_context() {
    let typed = |when: &str, t: KbType| fires(when, APP, |s| s.keyboard = Keyboard::Type(t));
    assert!(typed("{ kbtype = \"apple\" }", KbType::Apple));
    assert!(!typed("{ kbtype = \"apple\" }", KbType::Windows));
    assert!(typed(
        "{ kbtype = [\"ibm\", \"windows\"] }",
        KbType::Windows
    ));
    assert!(plain("{ context = \"terminal\" }", "kitty"));
    assert!(!plain("{ context = \"terminal\" }", APP));
    assert!(plain("{ context = \"gui\" }", APP));
}

#[test]
fn context_remote_selects_raw_rows() {
    let cfg = config(&[
        ("groups.toml", GROUPS),
        (
            "keymaps/t.toml",
            &keymap("t", "{ context = \"remote\" }", "\"RawSuper-K\" = \"F9\""),
        ),
    ]);
    let r = probe(&cfg, "remmina", &["keys:LEFTMETA+K"]);
    assert_eq!(outputs(&r), [["LEFTMETA", "F9"]]);
    let r = probe(&cfg, APP, &["keys:LEFTMETA+K"]);
    assert_eq!(outputs(&r), [["Ctrl-K"]]);
}

#[test]
fn desktop_distro_and_version() {
    let env = |when: &str, d: &str, distro: &str, v: Option<u32>| {
        fires(when, APP, |s| {
            s.env = Environment {
                desktop: d.into(),
                distro: distro.into(),
                desktop_version: v,
            }
        })
    };
    assert!(env("{ desktop = \"gnome\" }", "gnome", "", None));
    assert!(!env("{ desktop = \"gnome\" }", "kde", "", None));
    assert!(env("{ distro = \"fedora\" }", "", "fedora", None));
    assert!(!env("{ distro = \"fedora\" }", "", "ubuntu", None));
    assert!(env("{ desktop_version = \">=46\" }", "gnome", "", Some(47)));
    assert!(!env(
        "{ desktop_version = \">=46\" }",
        "gnome",
        "",
        Some(45)
    ));
    assert!(!env("{ desktop_version = \">=46\" }", "gnome", "", None));
}

#[test]
fn feature_and_setting() {
    let w = "{ feature = \"browser_shortcuts\" }";
    assert!(fires(w, APP, |s| s
        .features
        .push((Feature::BrowserShortcuts, true))));
    assert!(!fires(w, APP, |s| s
        .features
        .push((Feature::BrowserShortcuts, false))));
    let w = "{ setting = { multi_lang = true } }";
    let ml = |on: bool| {
        fires(w, APP, |s| {
            s.settings
                .push((Setting::MultiLang, SettingValue::Bool(on)))
        })
    };
    assert!(ml(true));
    assert!(!ml(false));
}

#[test]
fn numlock_capslock_and_state() {
    let w = "{ numlock = true, capslock = false }";
    assert!(fires(w, APP, |s| s.numlock = true));
    assert!(!fires(w, APP, |s| {
        s.numlock = true;
        s.capslock = true;
    }));
    let w = "{ state = { flag = true, dk = [\"´\", \"¨\"] } }";
    assert!(fires(w, APP, |s| {
        s.state.push(("flag".into(), "true".into()));
        s.state.push(("dk".into(), "¨".into()));
    }));
    assert!(!fires(w, APP, |s| s
        .state
        .push(("flag".into(), "true".into()))));
}

#[test]
fn no_focus_is_gui_with_an_empty_app() {
    let cfg = config_suspended(&[
        ("groups.toml", GROUPS),
        (
            "keymaps/t.toml",
            &keymap("t", "{ not_app = \"@filemanagers\" }", "\"Cmd-K\" = \"F9\""),
        ),
    ]);
    let mut rig = Rig::new(&cfg);
    assert_eq!(rig.engine.context(), cabbie_config::Context::Gui);
    assert_eq!(rig.engine.focus(), &Focus::default());
    rig.down(KBD, "LEFTMETA").tap("K").up(KBD, "LEFTMETA");
    assert_eq!(rig.take(), ["F9"]);
}

#[test]
fn context_resolution_prefers_remote_then_terminal() {
    let groups = "[app]\nterminals = [\"both\"]\nremotes = [\"both\"]\n";
    let cfg = config(&[("groups.toml", groups)]);
    let mut rig = Rig::new(&cfg);
    rig.focus("both");
    assert_eq!(rig.engine.context(), cabbie_config::Context::Remote);
    let report = rig.engine.context_report();
    assert_eq!(report.groups, ["remotes", "terminals"]);
}

#[test]
fn focus_dependent_parts_run_once_per_change_not_per_key() {
    let regex_heavy = "{ app = \"org\\\\.gnome\\\\..*\", title = \"(?i).*calc.*\" }";
    let cfg = config(&[
        (
            "keymaps/10.toml",
            &keymap("a", regex_heavy, "\"Cmd-K\" = \"F9\""),
        ),
        (
            "keymaps/20.toml",
            &keymap("b", "{ numlock = true }", "\"Cmd-J\" = \"F8\""),
        ),
    ]);
    let mut rig = Rig::new(&cfg);
    let mut focus = Focus {
        app_id: APP.into(),
        wm_class: APP.into(),
        title: "Calculator".into(),
    };
    let before = rig.engine.context_evaluations();
    rig.engine.set_focus(focus.clone(), &mut rig.out);
    let after_first = rig.engine.context_evaluations();
    assert_eq!(after_first, before + 2, "one evaluation per keymap");
    rig.down(KBD, "LEFTMETA");
    rig.tap("K");
    for _ in 0..100 {
        rig.tap("K").tap("J").tap("L");
    }
    rig.engine.set_locks(true, false);
    rig.tap("J");
    assert_eq!(
        rig.engine.context_evaluations(),
        after_first,
        "keys never evaluate"
    );
    rig.up(KBD, "LEFTMETA");
    let out = rig.take();
    assert_eq!(out.iter().filter(|t| *t == "F9").count(), 101);
    assert_eq!(out.last().unwrap(), "F8");
    // A focus change evaluates once more, as part of the change, so a key
    // decided after it already has the new lists (R-X-A-2).
    focus.title = "Other".into();
    rig.engine.set_focus(focus, &mut rig.out);
    assert_eq!(rig.engine.context_evaluations(), after_first + 2);
    rig.down(KBD, "LEFTMETA").tap("K").up(KBD, "LEFTMETA");
    assert_eq!(
        rig.engine.context_evaluations(),
        after_first + 2,
        "keys never evaluate"
    );
    assert_eq!(rig.take(), ["Ctrl-K"]);
}
