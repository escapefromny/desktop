//! The inventory behaviors that depend on time passing or on keys staying
//! held: modifier suspend (settings.md), bind hold (`bind(…)` rows) and
//! multitap by tap interval (diagnostics.md). They drive the engine on a
//! manual clock, which `cabbie test` cannot.
//!
//! The global suspend timeout is 0 ms (keys.md, Modifier suspend), so a
//! held role goes out through its default output as soon as it is pressed.

mod support;

use std::time::Duration;

use cabbie_core::{KeyValue, OutEvent};
use support::{Driver, config, option_emitted_within, scenario, set};

#[test]
fn settings_suspend_firefox() {
    // Held back for the 1 s override, then emitted when it expires. Electron
    // does the same as Gecko (settings.md), so VSCode has the override too.
    for app in ["firefox", "code"] {
        assert!(
            !option_emitted_within(app, Duration::from_millis(500)),
            "{app}"
        );
        assert!(
            option_emitted_within(app, Duration::from_millis(1001)),
            "{app}"
        );
    }
}

#[test]
fn settings_suspend_global() {
    // The global suspend timeout is 0: emitted at once.
    assert!(option_emitted_within(
        "org.gnome.Calculator",
        Duration::ZERO
    ));
}

#[test]
fn a_lone_cmd_tap_in_firefox_leaves_capslock_ctrl_down() {
    // `capslock_mode = "esc_and_lctrl"` holds CapsLock as a raw Left Ctrl in
    // GUI apps, and Cmd's lone tap is Left Ctrl too. Under Firefox's 1 s
    // suspend that tap comes on release, and must not lift the held Ctrl.
    let mut s = scenario("firefox");
    set(&mut s, "capslock_mode=esc_and_lctrl");
    let mut d = Driver::new(&s);
    let down =
        |d: &Driver| -> Vec<String> { d.engine.output_down().map(|k| k.to_string()).collect() };
    d.press("CAPSLOCK");
    d.wait(config().timeouts().global().multipurpose + Duration::from_millis(1));
    assert_eq!(down(&d), ["LEFTCTRL"], "held past the tap timeout");
    d.take_events();
    d.tap("LEFTMETA");
    assert!(d.take_events().is_empty(), "the lone tap emits nothing");
    assert_eq!(down(&d), ["LEFTCTRL"]);
    d.release("CAPSLOCK");
    assert!(down(&d).is_empty(), "releasing CapsLock lifts Ctrl");
}

/// Cmd held, Tab tapped twice, Cmd released, in `app`: the key events, as
/// `(key name, pressed)`.
fn cmd_tab_tab(app: &str) -> Vec<(String, bool)> {
    let mut d = Driver::new(&scenario(app));
    d.press("LEFTMETA");
    d.tap("TAB");
    d.tap("TAB");
    d.release("LEFTMETA");
    d.flush();
    d.take_events()
        .into_iter()
        .filter_map(|e| match e {
            OutEvent::Key { key, value, .. } => {
                Some((key.name().to_owned(), value == KeyValue::Press))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn enter_to_rename_task_switch_holds_alt() {
    // `bind(Alt-Tab)` (every-app.md, gui.all-apps): Alt stays down while Cmd
    // is, so a second Tab moves on in the switcher instead of reopening it.
    // Cmd goes out as Ctrl at once (suspend 0) and is lifted when the bind
    // fires.
    for app in ["org.gnome.Nautilus", "org.gnome.Calculator"] {
        let ctrl = |pressed| ("LEFTCTRL".to_owned(), pressed);
        let alt = |pressed| ("LEFTALT".to_owned(), pressed);
        let tab = |pressed| ("TAB".to_owned(), pressed);
        assert_eq!(
            cmd_tab_tab(app),
            [
                ctrl(true),
                ctrl(false),
                alt(true),
                tab(true),
                tab(false),
                tab(true),
                tab(false),
                alt(false)
            ],
            "{app}"
        );
    }
}

/// Shift-Option-Cmd-I typed `taps` times, `gap` apart, then the tap
/// interval left to pass: the output as report tokens, leaving out the
/// lone modifier taps the held roles emit at once (suspend 0).
fn diagnostics_i(taps: usize, gap: Duration) -> String {
    let mut d = Driver::new(&scenario("org.gnome.Calculator"));
    let interval = config().timeouts().global().tap_interval;
    for i in 0..taps {
        if i > 0 {
            d.wait(gap);
        }
        for k in ["LEFTSHIFT", "LEFTALT", "LEFTMETA"] {
            d.press(k);
        }
        d.tap("I");
        for k in ["LEFTMETA", "LEFTALT", "LEFTSHIFT"] {
            d.release(k);
        }
    }
    d.wait(interval + Duration::from_millis(1));
    let modifier = |t: &&str| {
        let key = t.rsplit('-').next().unwrap_or(t);
        ["LEFTCTRL", "LEFTALT", "LEFTSHIFT", "LEFTMETA"].contains(&key)
    };
    let out = d.take();
    let tokens: Vec<&str> = out.split(", ").filter(|t| !modifier(t)).collect();
    tokens.join(", ")
}

#[test]
fn diagnostics_multitap_by_tap_interval() {
    // diagnostics.md, `Shift-Option-Cmd-I`: one tap is the chord, two taps
    // within the tap interval (0.25 s) are the diagnostics builtin.
    let within = Duration::from_millis(100);
    let apart = Duration::from_millis(300);
    assert_eq!(diagnostics_i(1, within), "Ctrl-Alt-Shift-I");
    assert_eq!(diagnostics_i(2, within), "builtin(diagnostics)");
    assert_eq!(
        diagnostics_i(2, apart),
        "Ctrl-Alt-Shift-I, Ctrl-Alt-Shift-I"
    );
}
