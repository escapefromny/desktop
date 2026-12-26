//! The named tests the inventory's prose files give (deadkeys.md,
//! enter-to-rename.md, settings.md, groups.md, gaps.md S1), played against
//! the shipped tree. The ones that depend on timing are in
//! inventory_timing.rs. Each test is named after the inventory test it is:
//! `deadkeys/compose` is `deadkeys_compose`.

mod support;

use std::time::Duration;

use cabbie_config::{Context, DeviceMatch, KbType};
use cabbie_core::context::matched_groups;
use cabbie_core::env::{normalize_desktop, normalize_distro};
use cabbie_core::probe::Scenario;
use support::{Driver, config, disarmed, outputs, run, scenario, set, state};

/// `Option-E` with the U.S. Option characters: the acute accent typed and
/// selected (option-chars-us.md).
const ACUTE_ARMED: &str = "Ctrl-Shift-U, B, 4, SPACE, Shift-LEFT";
/// The acute accent typed on its own.
const ACUTE: &str = "Ctrl-Shift-U, B, 4, SPACE";

fn us(app: &str) -> Scenario {
    let mut s = scenario(app);
    set(&mut s, "option_chars=us");
    s
}

#[test]
fn deadkeys_compose() {
    let r = run(us("org.gnome.Calculator"), &["Option-E", "E"]);
    assert_eq!(outputs(&r), [ACUTE_ARMED, "Ctrl-Shift-U, E, 9, SPACE"]);
    assert_eq!(state(&r, "deadkey"), "");
}

#[test]
fn deadkeys_space_keeps_accent() {
    let r = run(us("org.gnome.Calculator"), &["Option-E", "Space"]);
    assert_eq!(outputs(&r), [ACUTE_ARMED, ACUTE]);
    assert_eq!(state(&r, "deadkey"), "");
}

#[test]
fn deadkeys_letter_after_accent() {
    let r = run(us("org.gnome.Calculator"), &["Option-E", "Q"]);
    assert_eq!(outputs(&r), [ACUTE_ARMED, &format!("{ACUTE}, Q")]);
    assert_eq!(state(&r, "deadkey"), "");
}

#[test]
fn deadkeys_other_key_clears() {
    let r = run(us("org.gnome.Calculator"), &["Option-E", "Cmd-S"]);
    assert_eq!(outputs(&r), [ACUTE_ARMED, "Ctrl-S"]);
    assert_eq!(state(&r, "deadkey"), "");
}

#[test]
fn deadkeys_rearm() {
    let r = run(us("org.gnome.Calculator"), &["Option-E", "Option-U"]);
    let diaeresis_armed = "Ctrl-Shift-U, A, 8, SPACE, Shift-LEFT";
    assert_eq!(
        outputs(&r),
        [ACUTE_ARMED, &format!("{ACUTE}, {diaeresis_armed}")]
    );
    assert_eq!(state(&r, "deadkey"), "\u{a8}");
}

#[test]
fn enter_to_rename_new_folder() {
    let r = run(
        scenario("org.gnome.Nautilus"),
        &["Enter", "Shift-Cmd-N", "Enter", "Enter"],
    );
    assert_eq!(outputs(&r), ["F2", "Ctrl-Shift-N", "ENTER", "F2"]);
}

#[test]
fn enter_to_rename_app_change() {
    let mut d = Driver::new(&scenario("org.gnome.Nautilus"));
    d.press("LEFTSHIFT");
    d.press("LEFTMETA");
    d.tap("N");
    d.release("LEFTMETA");
    d.release("LEFTSHIFT");
    d.flush();
    assert_eq!(d.take(), "Ctrl-Shift-N");
    assert_eq!(d.state("enter_rename"), "false");
    d.focus("org.gnome.Calculator", "");
    d.focus("org.gnome.Nautilus", "");
    // No key was pressed in between: cabbie resets on the app change
    // itself (README.md D5).
    assert_eq!(d.state("enter_rename"), "true");
    d.tap("ENTER");
    d.flush();
    assert_eq!(d.take(), "F2");
}

#[test]
fn enter_to_rename_history() {
    let r = run(
        scenario("org.gnome.Nautilus"),
        &["Cmd-Left", "Cmd-L", "Cmd-Left"],
    );
    assert_eq!(outputs(&r), ["Alt-LEFT", "Ctrl-L", "HOME"]);
}

#[test]
fn enter_to_rename_preset_disarmed() {
    // A preset holds from the first step (R-X-E-1). Disarmed, Enter is
    // Enter and re-arms (a toggle); Cmd-Left is Home and keeps it.
    for (step, want, after) in [("Enter", "ENTER", "true"), ("Cmd-Left", "HOME", "false")] {
        let r = run(disarmed("org.gnome.Nautilus"), &[step]);
        assert_eq!(outputs(&r), [want]);
        assert_eq!(state(&r, "enter_rename"), after, "{step}");
    }
}

/// Cmd-Left reads Enter-to-rename without changing it: Home before the
/// step shows it disarmed, Alt-Left after it re-armed.
#[test]
fn enter_to_rename_task_switch_rearms() {
    for (step, want) in [
        ("Cmd-Tab", "Alt-TAB"),
        ("Shift-Cmd-Tab", "Alt-Shift-TAB"),
        ("Cmd-Grave", "Alt-GRAVE"),
        ("Shift-Cmd-Grave", "Alt-Shift-GRAVE"),
    ] {
        let steps = ["Cmd-Left", step, "Cmd-Left"];
        let r = run(disarmed("org.gnome.Nautilus"), &steps);
        assert_eq!(outputs(&r), ["HOME", want, "Alt-LEFT"], "{step}");
        assert_eq!(state(&r, "enter_rename"), "true", "{step}");
    }
}

#[test]
fn enter_to_rename_launcher_rearms() {
    let mut s = disarmed("org.gnome.Nautilus");
    s.env.desktop = "gnome".into();
    let r = run(s, &["Cmd-Left", "Cmd-Space", "Cmd-Left"]);
    // The `launcher` setting, which the install binds to the overview.
    assert_eq!(outputs(&r), ["HOME", "Ctrl-Shift-SPACE", "Alt-LEFT"]);
    assert_eq!(state(&r, "enter_rename"), "true");
}

#[test]
fn enter_to_rename_flag_off() {
    // enter-to-rename.md: the flag gates nothing, at parity (gaps.md S2).
    let mut s = scenario("org.gnome.Nautilus");
    s.features
        .push(Scenario::feature("enter_to_rename=off").unwrap());
    assert_eq!(outputs(&run(s, &["Enter"])), ["F2"]);
}

#[test]
fn enter_to_rename_dialog_titles_keep_enter() {
    // Armed, but these windows are dialogs where Enter must confirm.
    let mut s = scenario("dolphin");
    s.focus.title = "Create New File".into();
    assert_eq!(outputs(&run(s, &["Enter"])), ["ENTER"]);
}

#[test]
fn settings_timeouts_and_throttle() {
    let cfg = config();
    let t = cfg.timeouts().global();
    assert_eq!(t.suspend, Duration::ZERO);
    assert_eq!(t.multipurpose, Duration::from_secs(1));
    assert_eq!(t.tap_interval, Duration::from_millis(250));
    assert_eq!(t.min_tap_delay, Duration::from_millis(70));
    let throttle = cfg.throttle();
    assert_eq!(throttle.pre(), Duration::from_millis(8));
    assert_eq!(throttle.post(), Duration::from_millis(12));
    assert_eq!(cfg.timeouts().overrides().len(), 2);
}

#[test]
fn modmaps_keypad_exclude() {
    // settings.md, Keypad exclusion: with the numpad forced, Kp1 stays Kp1
    // on the gaming mouse and on a device listed in `devices.keypad_exclude`,
    // and is 1 on any other device.
    for (device, want) in [("Razer Razer Naga X", "KP1"), ("cabbie-test kbd", "1")] {
        let mut s = scenario("org.gnome.Calculator");
        set(&mut s, "forced_numpad=true");
        s.device = device.into();
        assert_eq!(outputs(&run(s, &["keys:KP1"])), [want], "{device}");
    }
    // cabbie-devices resolves `devices.keypad_exclude` and hands the
    // verdict to the engine, so the listed device is driven directly.
    for (excluded, want) in [(true, "KP1"), (false, "1")] {
        let mut s = scenario("org.gnome.Calculator");
        set(&mut s, "forced_numpad=true");
        s.device = "cabbie-test kbd".into();
        let mut d = Driver::with_keypad_excluded(&s, excluded);
        d.tap("KP1");
        d.flush();
        assert_eq!(d.take(), want, "keypad_excluded={excluded}");
    }
}

#[test]
fn settings_keychron_k3_is_apple() {
    // keys-defaults.md, Device entries (inventory gaps.md S8): the one
    // shipped `devices.override` entry keeps the Keychron K3 an Apple
    // keyboard whatever pc_layout says.
    let cfg = config();
    let keychron = cfg
        .devices()
        .overrides()
        .iter()
        .find(|o| o.device == DeviceMatch::Name("Keychron Keychron K3".into()));
    assert_eq!(keychron.map(|o| o.kbtype), Some(KbType::Apple));
    assert_eq!(cfg.devices().overrides().len(), 1);
}

#[test]
fn settings_desktop_values() {
    assert_eq!(normalize_desktop("ubuntu:GNOME"), "gnome");
    assert_eq!(normalize_desktop("KDE"), "kde");
    assert_eq!(normalize_desktop("X-Cinnamon"), "cinnamon");
    assert_eq!(normalize_desktop("Unity:Unity7"), "unity");
    assert_eq!(normalize_distro("linuxmint"), "mint");
    assert_eq!(normalize_distro("pop"), "pop");
}

fn groups(app: &str, title: &str) -> Vec<String> {
    let mut s = Scenario::new(app);
    s.focus.title = title.into();
    matched_groups(&config(), &s.focus)
}

#[test]
fn groups_remmina_main_window_is_not_remote() {
    // gaps.md S1: the Remmina main window is a normal app, excluded by
    // title, under both of Remmina's app ids; its connection windows are
    // remotes, where roles are off. Cmd-C is typed as physical keys, so
    // the remote case shows the left Meta going out as itself.
    for app in ["org.remmina.Remmina", "remmina"] {
        let main = groups(app, "Remmina Remote Desktop Client");
        assert!(!main.contains(&"remotes".to_owned()), "{app}: {main:?}");
        let r = run(
            {
                let mut s = scenario(app);
                s.focus.title = "Remmina Remote Desktop Client".into();
                s
            },
            &["keys:LEFTMETA+C"],
        );
        assert_eq!(r.context, Context::Gui, "{app}");
        assert_eq!(outputs(&r), ["Ctrl-C"], "{app}");
        let session = groups(app, "my-server");
        assert!(
            session.contains(&"remotes".to_owned()),
            "{app}: {session:?}"
        );
        let r = run(
            {
                let mut s = scenario(app);
                s.focus.title = "my-server".into();
                s
            },
            &["keys:LEFTMETA+C"],
        );
        assert_eq!(r.context, Context::Remote, "{app}");
        assert_eq!(outputs(&r), ["Super-C"], "{app}: roles are off");
    }
}

#[test]
fn groups_jetbrains_toolbox_is_not_an_ide() {
    // groups.md: `jetbrains-(?!.*toolbox).*`, as a pattern and a `not_app`.
    assert!(groups("jetbrains-idea", "").contains(&"jetbrains".to_owned()));
    assert!(!groups("jetbrains-toolbox", "").contains(&"jetbrains".to_owned()));
}

#[test]
fn groups_thunderbird_compose_titles() {
    // Both localized forms reach the compose keymap.
    for title in ["Write: (no subject)", "Compose: (no subject)"] {
        let r = run(
            {
                let mut s = scenario("thunderbird");
                s.focus.title = title.into();
                s
            },
            &["Cmd-Delete"],
        );
        assert_eq!(outputs(&r), ["Shift-END, DELETE"], "{title}");
    }
}

#[test]
fn dialogs_tabs_ctrl_tab_either_shift() {
    // dialogs.md, dialogs.tabs-ctrl-tab: the rows say Shift without a side,
    // so the right Shift reaches them too, in a GUI app and in a terminal.
    let steps = ["Left", "LeftBrace", "Right", "RightBrace"].map(|k| format!("RShift-Cmd-{k}"));
    for (app, context) in [("console", Context::Gui), ("kitty", Context::Terminal)] {
        let r = run(scenario(app), &steps.each_ref().map(String::as_str));
        assert_eq!(r.context, context, "{app}");
        let expected = ["Ctrl-Shift-TAB", "Ctrl-Shift-TAB", "Ctrl-TAB", "Ctrl-TAB"];
        assert_eq!(outputs(&r), expected, "{app}");
    }
}
