//! `settings.toml`: timeouts, throttle, launcher, screen focus, devices and
//! notifications.

mod common;

use std::time::Duration;

use cabbie_config::{DeviceMatch, DeviceOverride, KbType, Launcher, Throttle};
use common::*;

fn settings_errors(text: &str) -> Vec<String> {
    errors(&[("settings.toml", text)])
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn timeouts_and_per_app_overrides() {
    let cfg = load(&[
        ("groups.toml", "[app]\nff = \"firefox\"\ncode = \"code\"\n"),
        (
            "settings.toml",
            r#"
[timeouts]
suspend_ms = 5
tap_interval_ms = 400

[[timeouts.override]]
when = { app = "@ff" }
suspend_ms = 1000

[[timeouts.override]]
when = { app = ["@ff", "@code"] }
suspend_ms = 2000
tap_interval_ms = 1500
pointer_recency_ms = 0
"#,
        ),
    ]);
    let t = cfg.timeouts();
    assert_eq!(t.global().suspend, ms(5));
    assert_eq!(t.global().tap_interval, ms(400));
    assert_eq!(t.global().multipurpose, ms(1000), "unset keeps the default");
    assert_eq!(t.overrides().len(), 2);

    let firefox = World::new().app("firefox");
    let v = t.resolve(|c| firefox.matches(c));
    // First matching override wins per timeout: suspend from the first,
    // tap_interval and pointer_recency from the second.
    assert_eq!(
        (v.suspend, v.tap_interval, v.pointer_recency),
        (ms(1000), ms(1500), ms(0))
    );
    assert_eq!(v.multipurpose, ms(1000));

    let code = World::new().app("code");
    let v = t.resolve(|c| code.matches(c));
    assert_eq!((v.suspend, v.tap_interval), (ms(2000), ms(1500)));

    let other = World::new().app("gedit");
    assert_eq!(t.resolve(|c| other.matches(c)), t.global());
}

#[test]
fn resolve_asks_each_override_at_most_once_and_skips_settled_ones() {
    let cfg = load(&[(
        "settings.toml",
        "[[timeouts.override]]\nwhen = {}\nsuspend_ms = 1\n[[timeouts.override]]\nwhen = {}\nsuspend_ms = 2\n[[timeouts.override]]\nwhen = {}\nmultipurpose_ms = 100\n",
    )]);
    let mut calls = 0;
    let v = cfg.timeouts().resolve(|_| {
        calls += 1;
        true
    });
    assert_eq!((v.suspend, v.multipurpose), (ms(1), ms(100)));
    assert_eq!(calls, 2, "the second override sets nothing still open");
}

#[test]
fn resolve_indexed_passes_each_overrides_position() {
    let cfg = load(&[(
        "settings.toml",
        "[[timeouts.override]]\nwhen = {}\nsuspend_ms = 1\n[[timeouts.override]]\nwhen = {}\nsuspend_ms = 2\nmultipurpose_ms = 100\n",
    )]);
    let mut seen = Vec::new();
    let v = cfg.timeouts().resolve_indexed(|i, _| {
        seen.push(i);
        i == 1
    });
    assert_eq!(seen, [0, 1]);
    assert_eq!((v.suspend, v.multipurpose), (ms(2), ms(100)), "only #1");
    let none = cfg.timeouts().resolve_indexed(|_, _| false);
    assert_eq!(none, cfg.timeouts().global());
}

#[test]
fn timeout_ranges_and_errors() {
    assert_eq!(
        settings_errors(
            "[timeouts]\ntap_interval_ms = 149\nmin_tap_delay_ms = 501\nsuspend_ms = 0.5\nmultipurpose_ms = 10001\npointer_recency_ms = -1\nsuspend = 1\n"
        ),
        [
            "settings.toml:2:19: `tap_interval_ms` must be from 150 to 1500",
            "settings.toml:3:20: `min_tap_delay_ms` must be from 50 to 500",
            "settings.toml:4:14: expected `suspend_ms` as an integer, found a float",
            "settings.toml:5:19: `multipurpose_ms` must be from 50 to 10000",
            "settings.toml:6:22: `pointer_recency_ms` must be from 0 to 10000",
            "settings.toml:7:1: unknown key `suspend` in [timeouts]; expected suspend_ms, multipurpose_ms, tap_interval_ms, min_tap_delay_ms, pointer_recency_ms, override",
        ]
    );
    let ok = load(&[(
        "settings.toml",
        "[timeouts]\ntap_interval_ms = 150\nmin_tap_delay_ms = 500\nsuspend_ms = 10_000\nmultipurpose_ms = 0x32\n",
    )]);
    let g = ok.timeouts().global();
    assert_eq!(
        (g.tap_interval, g.min_tap_delay, g.suspend, g.multipurpose),
        (ms(150), ms(500), ms(10_000), ms(50))
    );
}

#[test]
fn timeout_override_errors() {
    assert_eq!(
        settings_errors(
            "[[timeouts.override]]\nsuspend_ms = 1\n[[timeouts.override]]\nwhen = {}\n[[timeouts.override]]\nwhen = { app = \"@nope\" }\nsuspend_ms = 1\nbogus = 1\n"
        ),
        [
            "settings.toml:1:1: a timeout override needs `when`",
            "settings.toml:3:1: a timeout override needs at least one timeout",
            "settings.toml:6:16: unknown group `@nope`",
            "settings.toml:8:1: unknown key `bogus` in a timeout override; expected suspend_ms, multipurpose_ms, tap_interval_ms, min_tap_delay_ms, pointer_recency_ms, when",
        ]
    );
}

#[test]
fn throttle() {
    let cfg = load(&[("settings.toml", "[throttle]\npre_ms = 0\npost_ms = 150\n")]);
    assert_eq!(
        (cfg.throttle().pre(), cfg.throttle().post()),
        (ms(0), ms(150))
    );
    assert_eq!(Throttle::default().pre(), ms(8));
    assert_eq!(
        settings_errors("[throttle]\npre_ms = 151\npost_ms = -1\nmid_ms = 3\n"),
        [
            "settings.toml:2:10: `pre_ms` must be from 0 to 150",
            "settings.toml:3:11: `post_ms` must be from 0 to 150",
            "settings.toml:4:1: unknown key `mid_ms` in [throttle]; expected pre_ms, post_ms",
        ]
    );
}

#[test]
fn launcher_chord_or_exec() {
    let cfg = load(&[("settings.toml", "launcher = \"Super-A\"\n")]);
    assert_eq!(cfg.launcher(), &Launcher::Chord("Super-A".parse().unwrap()));
    let cfg = load(&[(
        "settings.toml",
        "launcher = { exec = [\"ulauncher-toggle\", \"--x\"] }\n",
    )]);
    assert_eq!(
        cfg.launcher(),
        &Launcher::Exec(vec!["ulauncher-toggle".into(), "--x".into()])
    );
    assert_eq!(
        settings_errors("launcher = \"Shift-Cmd-Space\"\n"),
        [
            "settings.toml:1:19: `Cmd` is a role; the right side uses output modifiers (Ctrl, Alt, Shift, Super, AltGr)"
        ]
    );
    assert_error(
        &[("settings.toml", "launcher = { exec = [] }\n")],
        "settings.toml:1:21: `exec` needs at least the program to run",
    );
    assert_error(
        &[("settings.toml", "launcher = { exec = [\"\"] }\n")],
        "settings.toml:1:22: the program to `exec` is empty",
    );
    assert_error(
        &[("settings.toml", "launcher = { exec = \"sh -c x\" }\n")],
        "settings.toml:1:21: expected an array, found a string",
    );
    assert_eq!(
        settings_errors("launcher = { run = [\"x\"] }\n"),
        [
            "settings.toml:1:12: a launcher table needs `exec`",
            "settings.toml:1:14: unknown key `run` in launcher; expected exec",
        ]
    );
    assert_error(
        &[("settings.toml", "launcher = 3\n")],
        "settings.toml:1:12: expected a chord string or an `exec` table, found an integer",
    );
}

#[test]
fn screen_focus_and_notifications() {
    let cfg = load(&[(
        "settings.toml",
        "[screen_focus]\nwatch = false\n[notifications]\ncapslock = false\nconfig_errors = false\n",
    )]);
    assert!(!cfg.screen_focus().watch);
    let n = cfg.notifications();
    assert!(!n.capslock && !n.config_errors && n.numlock && n.forced_numpad);
    assert_eq!(
        settings_errors("[screen_focus]\nwatch = \"yes\"\n[notifications]\nbell = true\n"),
        [
            "settings.toml:2:9: expected true or false, found a string",
            "settings.toml:4:1: unknown key `bell` in [notifications]; expected capslock, numlock, forced_numpad, config_errors",
        ]
    );
}

#[test]
fn device_rules() {
    let cfg = load(&[(
        "settings.toml",
        r#"
[devices]
include = ["RustDesk UInput Keyboard", { id = "b0006:v0000:p0000:e0000:n1f2e" }]
exclude = [{ path = "/dev/input/by-id/usb-Razer-event-kbd" }, { uniq = "aa:bb" }]
keypad_exclude = ["Razer Naga"]

[[devices.override]]
name = "Keychron K3"
kbtype = "windows"
"#,
    )]);
    let d = cfg.devices();
    assert_eq!(
        d.include(),
        [
            DeviceMatch::Name("RustDesk UInput Keyboard".into()),
            DeviceMatch::Id("b0006:v0000:p0000:e0000:n1f2e".into())
        ]
    );
    assert_eq!(
        d.exclude(),
        [
            DeviceMatch::Path("/dev/input/by-id/usb-Razer-event-kbd".into()),
            DeviceMatch::Uniq("aa:bb".into())
        ]
    );
    assert_eq!(d.keypad_exclude(), [DeviceMatch::Name("Razer Naga".into())]);
    assert_eq!(
        d.overrides(),
        [DeviceOverride {
            device: DeviceMatch::Name("Keychron K3".into()),
            kbtype: KbType::Windows
        }]
    );
}

#[test]
fn device_rule_errors() {
    assert_eq!(
        settings_errors(
            r#"[devices]
include = [{ name = "a", uniq = "b" }, { path = "event3" }, { id = "x" }, "", 5]
exclude = "x"
[[devices.override]]
name = "K"
[[devices.override]]
uniq = "u"
kbtype = "mac"
[[devices.override]]
kbtype = "apple"
"#
        ),
        [
            "settings.toml:2:12: a device rule needs exactly one of name, path, id, uniq",
            "settings.toml:2:49: device paths start with /dev/input/",
            "settings.toml:2:68: invalid device id `x`; expected b<bus>:v<vendor>:p<product>:e<version>:n<hash>[@<phys>]",
            "settings.toml:2:75: empty device name",
            "settings.toml:2:79: expected a device name or a table, found an integer",
            "settings.toml:3:11: expected an array, found a string",
            "settings.toml:4:1: a device override needs `kbtype`",
            "settings.toml:8:10: unknown kbtype `mac`; expected one of: apple, windows, ibm, chromebook",
            "settings.toml:9:1: a device rule needs exactly one of name, path, id, uniq",
        ]
    );
}
