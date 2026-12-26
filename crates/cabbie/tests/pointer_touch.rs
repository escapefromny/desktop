//! A touchpad and an undecided CapsLock on the shipped tree, with a
//! tap-and-hold `capslock_mode` chosen (keys.md, Pointer awareness; owner
//! ruling R-R3-AB-1): raw touchpad frames go
//! through cabbie-devices' real translator and its reports into the real
//! engine. Touch contact is motion, so a CapsLock tap made while a finger,
//! fingers or a pen land still types Esc; a physical click or a stylus
//! button decides CapsLock as Cmd, so the click is a Ctrl-click.

mod support;

use std::time::{Duration, Instant};

use cabbie_core::{DeviceId, KeyValue, OutEvent};
use cabbie_devices::daemon::{DeviceMsg, RawEvent};
use cabbie_devices::linux::translate::{EV_SYN, Kind, SYN_REPORT, Translator};
use support::{Driver, scenario, set};

const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const BTN_LEFT: u16 = 0x110;
const BTN_TOOL_PEN: u16 = 0x140;
const BTN_TOOL_FINGER: u16 = 0x145;
const BTN_TOUCH: u16 = 0x14a;
const BTN_STYLUS: u16 = 0x14b;
const BTN_TOOL_DOUBLETAP: u16 = 0x14d;
const ABS_X: u16 = 0x00;
const ABS_MT_POSITION_X: u16 = 0x35;
const TOUCHPAD: DeviceId = DeviceId(40);

const APP: &str = "firefox";

/// The tap-and-hold CapsLock modes the shipped tree has.
const MODES: [&str; 3] = ["esc_and_cmd", "esc_and_lctrl", "caps_and_cmd"];

fn ev(kind: u16, code: u16, value: i32) -> RawEvent {
    RawEvent { kind, code, value }
}

/// An engine on the shipped tree, and a watched touchpad's translator.
struct Rig {
    d: Driver,
    pad: Translator,
    now: Instant,
}

impl Rig {
    fn new(mode: &str) -> Rig {
        let mut s = scenario(APP);
        set(&mut s, &format!("capslock_mode={mode}"));
        Rig {
            d: Driver::new(&s),
            pad: Translator::new(TOUCHPAD, Kind::Pointer),
            now: Instant::now(),
        }
    }

    fn wait(&mut self, ms: u64) {
        let by = Duration::from_millis(ms);
        self.now += by;
        self.d.wait(by);
    }

    /// The keys sent since the last call, as `+NAME` and `-NAME`.
    fn keys(&mut self) -> Vec<String> {
        self.d
            .take_events()
            .into_iter()
            .filter_map(|e| match e {
                OutEvent::Key { key, value, .. } => {
                    let sign = if value == KeyValue::Press { '+' } else { '-' };
                    Some(format!("{sign}{}", key.name()))
                }
                _ => None,
            })
            .collect()
    }

    /// Feeds one frame (`SYN_REPORT` added) from the touchpad and hands
    /// the translator's reports to the engine.
    fn frame(&mut self, events: &[RawEvent]) {
        let mut out = Vec::new();
        for &e in events.iter().chain(&[ev(EV_SYN, SYN_REPORT, 0)]) {
            self.pad.feed(e, self.now, &mut out);
        }
        for msg in out {
            match msg {
                DeviceMsg::Activity { kind, .. } => self.d.pointer(kind),
                other => panic!("a watched pointer reported {other:?}"),
            }
        }
    }
}

/// What a plain CapsLock tap, with no pointer in it, gives on the shipped
/// defaults.
fn plain_tap(mode: &str) -> Vec<String> {
    let mut r = Rig::new(mode);
    r.d.press("CAPSLOCK");
    r.wait(40);
    r.d.release("CAPSLOCK");
    r.keys()
}

/// A CapsLock tap with `contact` (one frame, then a slide) 20 ms into it.
fn tap_with(mode: &str, contact: &[RawEvent]) -> Vec<String> {
    let mut r = Rig::new(mode);
    r.d.press("CAPSLOCK");
    r.wait(20);
    r.frame(contact);
    for x in 1..4 {
        r.wait(5);
        r.frame(&[
            ev(EV_ABS, ABS_MT_POSITION_X, 100 + x),
            ev(EV_ABS, ABS_X, 100 + x),
        ]);
    }
    r.wait(5);
    assert_eq!(
        r.keys(),
        [] as [&str; 0],
        "undecided while the finger lands"
    );
    r.d.release("CAPSLOCK");
    r.keys()
}

#[test]
fn the_shipped_caps_tap_is_esc() {
    // The control: `esc_and_cmd` taps CapsLock as Esc.
    assert_eq!(plain_tap("esc_and_cmd"), ["+ESC", "-ESC"]);
    assert_eq!(plain_tap("caps_and_cmd"), ["+CAPSLOCK", "-CAPSLOCK"]);
}

#[test]
fn a_caps_tap_while_touch_contact_lands_still_types_esc() {
    let finger = [
        ev(EV_KEY, BTN_TOUCH, 1),
        ev(EV_KEY, BTN_TOOL_FINGER, 1),
        ev(EV_ABS, ABS_MT_POSITION_X, 100),
    ];
    let two_fingers = [
        ev(EV_KEY, BTN_TOUCH, 1),
        ev(EV_KEY, BTN_TOOL_DOUBLETAP, 1),
        ev(EV_ABS, ABS_MT_POSITION_X, 100),
    ];
    let pen = [
        ev(EV_KEY, BTN_TOOL_PEN, 1),
        ev(EV_KEY, BTN_TOUCH, 1),
        ev(EV_ABS, ABS_X, 100),
    ];
    for (name, contact) in [
        ("finger", &finger[..]),
        ("two fingers", &two_fingers[..]),
        ("pen", &pen[..]),
    ] {
        for mode in MODES {
            assert_eq!(tap_with(mode, contact), plain_tap(mode), "{mode}: {name}");
        }
    }
}

#[test]
fn a_physical_click_while_caps_is_held_is_a_ctrl_click() {
    // A clickpad press (touch and BTN_LEFT in one frame) and a stylus
    // button are physical: CapsLock resolves as Cmd before the click.
    for (name, click) in [
        (
            "clickpad",
            [ev(EV_KEY, BTN_TOUCH, 1), ev(EV_KEY, BTN_LEFT, 1)],
        ),
        (
            "stylus",
            [ev(EV_ABS, ABS_X, 100), ev(EV_KEY, BTN_STYLUS, 1)],
        ),
    ] {
        let mut r = Rig::new("esc_and_cmd");
        r.d.press("CAPSLOCK");
        r.wait(20);
        r.frame(&click);
        assert_eq!(
            r.keys(),
            ["+LEFTCTRL"],
            "{name}: Ctrl down before the click"
        );
        r.wait(20);
        r.d.release("CAPSLOCK");
        assert_eq!(r.keys(), ["-LEFTCTRL"], "{name}: no Esc");
    }
}

#[test]
fn a_caps_held_tap_to_click_is_ctrl_only_after_the_multipurpose_timeout() {
    // The accepted cost: libinput synthesizes tap-to-click, so cabbie sees
    // only the touch, and CapsLock becomes Cmd once `multipurpose_ms`
    // (1000 ms shipped) has passed.
    let mut r = Rig::new("esc_and_cmd");
    r.d.press("CAPSLOCK");
    r.wait(20);
    r.frame(&[ev(EV_KEY, BTN_TOUCH, 1), ev(EV_KEY, BTN_TOOL_FINGER, 1)]);
    r.wait(960);
    assert_eq!(r.keys(), [] as [&str; 0], "still undecided at 980 ms");
    r.wait(20);
    assert_eq!(r.keys(), ["+LEFTCTRL"], "held as Cmd at 1000 ms");
    r.d.release("CAPSLOCK");
    assert_eq!(r.keys(), ["-LEFTCTRL"]);
}
