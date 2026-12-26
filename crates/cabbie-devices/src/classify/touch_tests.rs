//! Keyboards with touch axes on the same device (keys.md, Devices: only
//! `EV_REL` and `BTN_*` are forwarded, so a grab would kill the touch
//! surface). Unless an include rule names one, it is watched like a
//! pointer, never grabbed.

use super::tests::{check, grab, no_rules};
use super::*;
use crate::facts::{Bits, EV_REL};
use crate::fixtures::*;

fn include() -> (DeviceRules, DeviceMatch) {
    let r = rules("[devices]\ninclude = [\"Touch Keyboard\"]\n");
    (r, DeviceMatch::Name("Touch Keyboard".into()))
}

#[test]
fn a_keyboard_with_touch_axes_is_watched_not_grabbed() {
    // keys.md, Devices: pointers (EV_REL or touch axes) are watched. A
    // grab would kill the touch surface, so it is watched like a touchpad,
    // and its touch contact and motion still resume a suspended modifier
    // (R-R2-B-2).
    let kb = touch_keyboard();
    assert!(kb.caps.is_keyboard() && kb.caps.has_touch() && !kb.caps.has_rel());
    check(
        &kb,
        &no_rules(),
        Class::Keyboard,
        Handling::Watch,
        Reason::TouchKeyboard,
    );
    // Touch axes and EV_REL: still only watched, the touch surface would
    // die.
    let mut both = touch_keyboard();
    both.caps.ev.set(EV_REL);
    both.caps.rel = Bits::of(&[0, 1]);
    check(
        &both,
        &no_rules(),
        Class::Keyboard,
        Handling::Watch,
        Reason::TouchKeyboard,
    );
}

#[test]
fn an_include_rule_grabs_it_and_forwards_only_rel() {
    let (r, rule) = include();
    check(
        &touch_keyboard(),
        &r,
        Class::Keyboard,
        grab(false),
        Reason::IncludedTouchKeyboard(rule.clone()),
    );
    let mut both = touch_keyboard();
    both.caps.ev.set(EV_REL);
    both.caps.rel = Bits::of(&[0, 1]);
    check(
        &both,
        &r,
        Class::Keyboard,
        grab(true),
        Reason::IncludedTouchKeyboard(rule),
    );
}

#[test]
fn exclusion_and_virtual_still_come_first() {
    let r = rules("[devices]\nexclude = [\"Touch Keyboard\"]\ninclude = [\"Touch Keyboard\"]\n");
    let rule = DeviceMatch::Name("Touch Keyboard".into());
    check(
        &touch_keyboard(),
        &r,
        Class::Ignored,
        Handling::Leave,
        Reason::Excluded(rule.clone()),
    );
    let mut virt = touch_keyboard();
    virt.devpath = "/devices/virtual/input/input50".into();
    check(
        &virt,
        &no_rules(),
        Class::Virtual,
        Handling::Leave,
        Reason::Virtual { bus: false },
    );
    // Included, a virtual one says why it is grabbed as virtual.
    let (r, rule) = include();
    check(
        &virt,
        &r,
        Class::Keyboard,
        grab(false),
        Reason::IncludedVirtual(rule),
    );
}

#[test]
fn rel_alone_is_a_combo_receiver_and_include_rules_on_physical_devices_change_nothing() {
    check(
        &combo_receiver(),
        &no_rules(),
        Class::Keyboard,
        grab(true),
        Reason::ComboReceiver,
    );
    let r = rules(
        "[devices]\ninclude = [\"Wireless Combo Receiver\", \"Logitech USB Optical Mouse\"]\n",
    );
    check(
        &combo_receiver(),
        &r,
        Class::Keyboard,
        grab(true),
        Reason::ComboReceiver,
    );
    // A touchpad (touch axes, no letter keys) is a pointer, included or not.
    check(
        &touchpad(),
        &r,
        Class::Pointer,
        Handling::Watch,
        Reason::Pointer,
    );
    check(
        &mouse(),
        &r,
        Class::Pointer,
        Handling::Watch,
        Reason::Pointer,
    );
}
