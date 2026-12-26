//! `DisplayChords` through the session on a private bus (C1-a, C1-c,
//! C1-g): it answers from the live config, switches and keyboard, one
//! answer per accelerator, and changes nothing: no `StatusChanged`, the
//! same `Status()`, the same focus, and typing afterwards is unaffected.

use super::*;

fn rig() -> Rig {
    Rig::start(Options {
        files: vec![
            groups(),
            keymap("one", "{}", "\"Cmd-K\" = \"F9\""),
            keymap("term", "{ context = \"terminal\" }", "\"Cmd-J\" = \"F8\""),
        ],
        devices: kbd(),
        ..Options::default()
    })
}

/// `DisplayChords(app_id, wm_class, accels)` on the rig.
fn ask(rig: &Rig, app_id: &str, wm_class: &str, accels: &[&str]) -> Vec<String> {
    rig.call("DisplayChords", &(app_id, wm_class, accels.to_vec()))
        .unwrap()
        .body()
        .deserialize()
        .unwrap()
}

const ACCELS: [&str; 4] = ["F9", "F8", "<Primary>", "not an accelerator"];

#[test]
fn it_answers_for_the_app_asked_about_from_the_live_config() {
    let rig = rig();
    assert_eq!(
        ask(&rig, "org.gnome.TextEditor", "gnome-text-editor", &ACCELS),
        ["Cmd-K", "F8", "", ""],
        "F8 itself passes through where the terminal keymap does not apply"
    );
    assert_eq!(
        ask(&rig, "kitty", "kitty", &ACCELS),
        ["Cmd-K", "Cmd-J", "", ""],
        "the terminal keymap applies to a terminal"
    );
    assert!(ask(&rig, "kitty", "kitty", &[]).is_empty());
}

#[test]
fn it_changes_nothing_and_sends_no_signal() {
    let mut rig = rig();
    rig.call(
        "SetFocus",
        &("org.gnome.TextEditor", "gnome-text-editor", "notes"),
    )
    .unwrap();
    rig.settle();
    let before = rig.dict();
    let n = rig.count(|r| {
        // Another app than the one focused, more than once.
        for _ in 0..3 {
            assert_eq!(ask(r, "kitty", "kitty", &ACCELS)[1], "Cmd-J");
        }
    });
    assert_eq!(n, 0);
    assert_eq!(rig.dict(), before, "Status, focus included, is unchanged");
    let keys = rig.cmd("K");
    assert!(presses(&keys, "F9"), "typing still remaps: {keys:?}");
    let keys = rig.cmd("J");
    assert!(!presses(&keys, "F8"), "still not a terminal: {keys:?}");
    assert!(rig.runtime_toml().is_none(), "nothing saved");
}

#[test]
fn a_disabled_or_unfocused_cabbie_shows_nothing() {
    let mut rig = rig();
    let nothing = ["", "", "", ""];
    rig.call("SetEnabled", &(false,)).unwrap();
    assert_eq!(ask(&rig, "kitty", "kitty", &ACCELS), nothing);
    rig.call("SetEnabled", &(true,)).unwrap();
    assert_eq!(ask(&rig, "kitty", "kitty", &ACCELS)[0], "Cmd-K");
    rig.call("SetScreenFocus", &(false,)).unwrap();
    assert_eq!(ask(&rig, "kitty", "kitty", &ACCELS), nothing);
    rig.call("SetScreenFocus", &(true,)).unwrap();
    rig.settle();
    assert_eq!(ask(&rig, "kitty", "kitty", &ACCELS)[0], "Cmd-K");
}

#[test]
fn after_a_reload_it_answers_from_the_new_config() {
    let mut rig = rig();
    let before = rig.status().engine.keymap_generation;
    let (rel, text) = keymap("one", "{}", "\"Cmd-L\" = \"F9\"");
    rig.dir.write(&format!("keys/{rel}"), &text);
    while rig.status().engine.keymap_generation == before {
        rig.signals.next();
    }
    assert_eq!(ask(&rig, "kitty", "kitty", &ACCELS)[0], "Cmd-L");
}

#[test]
fn it_answers_for_the_keyboard_status_reports() {
    let mut rig = Rig::start(Options {
        files: vec![keymap(
            "other",
            "{ device = \"other kbd\" }",
            "\"Cmd-H\" = \"F7\"",
        )],
        devices: vec![keyboard(4, "test kbd"), keyboard(5, "other kbd")],
        ..Options::default()
    });
    // The first keyboard has no keymap for F7, so only F7 itself makes it.
    assert_eq!(
        ask(&rig, "kitty", "kitty", &["F7"]),
        ["F7"],
        "the first one"
    );
    let other = rig.id("event5");
    rig.key(other, code("Q"), 1);
    rig.key(other, code("Q"), 0);
    rig.settle();
    assert_eq!(ask(&rig, "kitty", "kitty", &["F7"]), ["Cmd-H"], "typed on");
}

#[test]
fn the_print_screen_key_is_answered_as_print() {
    // A config's `Print` is KEY_PRINT, which types the same keysym as the
    // Print Screen key (KEY_SYSRQ), so it counts for the `Print`
    // accelerator; the Print Screen key itself is named PRINT.
    let rig = Rig::start(Options {
        files: vec![
            groups(),
            keymap("shot", "{ context = \"gui\" }", "\"Cmd-L\" = \"Print\""),
        ],
        devices: kbd(),
        ..Options::default()
    });
    let accels = ["Print", "<Shift>Print", "<Alt>Print"];
    assert_eq!(
        ask(&rig, "org.gnome.TextEditor", "gnome-text-editor", &accels),
        ["Cmd-L", "Shift-PRINT", "Option-PRINT"]
    );
    assert_eq!(
        ask(&rig, "kitty", "kitty", &accels),
        ["PRINT", "Shift-PRINT", "Option-PRINT"]
    );
}

/// Every file of the shipped tree (`keys/` of the configs repo) as
/// (relative path, text), and its settings with the screen-focus watcher
/// off, as the rig needs.
fn shipped() -> (String, Vec<(String, String)>) {
    let root = crate::configs_dir::configs_dir("keys").join("keys");
    let settings = std::fs::read_to_string(root.join("settings.toml"))
        .unwrap()
        .replace(
            "[screen_focus]\nwatch = true\n",
            "[screen_focus]\nwatch = false\n",
        );
    let mut files = Vec::new();
    for dir in ["", "keymaps", "modmaps"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if path.is_file() && name != "settings.toml" {
                let rel = if dir.is_empty() {
                    name.to_owned()
                } else {
                    format!("{dir}/{name}")
                };
                files.push((rel, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    (settings, files)
}

#[test]
fn the_shipped_tree_answers_gnomes_log_out_and_lock_keys_on_ubuntu() {
    // What the EscapeFromNY system menu asks for its Log Out and Lock
    // Screen hints: GNOME's `logout` and `screensaver` bindings.
    let (settings, files) = shipped();
    assert!(settings.contains("watch = false"), "the watcher is off");
    let rig = Rig::start(Options {
        settings: Some(settings),
        files,
        devices: kbd(),
        environment: cabbie_core::env::Environment {
            desktop: "gnome".into(),
            distro: "ubuntu".into(),
            desktop_version: Some(49),
        },
        ..Options::default()
    });
    let accels = ["<Control><Alt>Delete", "<Super>l"];
    for (app_id, wm_class) in [
        ("org.gnome.Nautilus", "org.gnome.Nautilus"),
        ("kitty", "kitty"),
    ] {
        assert_eq!(
            ask(&rig, app_id, wm_class, &accels),
            ["Cmd-Shift-Q", "Cmd-Ctrl-Q"],
            "{wm_class}"
        );
    }
}
