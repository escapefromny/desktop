use super::*;
use crate::fixtures::*;
use crate::mode::TestPrefix;

pub(super) fn no_rules() -> DeviceRules {
    DeviceRules::default()
}

pub(super) fn grab(forward_pointer: bool) -> Handling {
    Handling::Grab { forward_pointer }
}

pub(super) fn check(
    facts: &DeviceFacts,
    rules: &DeviceRules,
    class: Class,
    handling: Handling,
    reason: Reason,
) {
    let got = classify(facts, rules, &Mode::Normal);
    assert_eq!(
        got,
        Classified {
            class,
            handling,
            reason
        },
        "{}",
        facts.name
    );
}

#[test]
fn every_test_plan_device_with_no_rules() {
    use Class::*;
    let r = no_rules();
    check(
        &laptop_keyboard(),
        &r,
        Keyboard,
        grab(false),
        Reason::Keyboard,
    );
    check(
        &magic_keyboard(),
        &r,
        Keyboard,
        grab(false),
        Reason::Keyboard,
    );
    check(&keychron(true), &r, Keyboard, grab(false), Reason::Keyboard);
    check(
        &keychron(false),
        &r,
        Keyboard,
        grab(false),
        Reason::Keyboard,
    );
    check(
        &combo_receiver(),
        &r,
        Keyboard,
        grab(true),
        Reason::ComboReceiver,
    );
    check(
        &rustdesk(),
        &r,
        Virtual,
        Handling::Leave,
        Reason::Virtual { bus: false },
    );
    check(
        &ydotool(),
        &r,
        Virtual,
        Handling::Leave,
        Reason::Virtual { bus: false },
    );
    check(
        &cabbie_keyboard("cabbie keyboard"),
        &r,
        Virtual,
        Handling::Leave,
        Reason::OwnOutput,
    );
    check(
        &cabbie_pointer("cabbie pointer"),
        &r,
        Virtual,
        Handling::Leave,
        Reason::OwnOutput,
    );
    check(&mouse(), &r, Pointer, Handling::Watch, Reason::Pointer);
    check(&touchpad(), &r, Pointer, Handling::Watch, Reason::Pointer);
    check(
        &power_button(),
        &r,
        Ignored,
        Handling::Leave,
        Reason::NotInput,
    );
}

fn test_mode() -> Mode {
    Mode::Test(TestPrefix::new("cabbie-test-c1").unwrap())
}

#[test]
fn test_mode_leaves_every_other_device_alone() {
    let m = test_mode();
    let r = rules("[devices]\ninclude = [\"RustDesk UInput Keyboard\"]\n");
    for f in [
        laptop_keyboard(),
        magic_keyboard(),
        combo_receiver(),
        rustdesk(),
        mouse(),
        touchpad(),
        cabbie_keyboard("cabbie-test-c2 kbd"),
    ] {
        let got = classify(&f, &r, &m);
        assert_eq!(got.handling, Handling::Leave, "{}", f.name);
        assert_eq!(got.reason, Reason::NotUnderTestPrefix, "{}", f.name);
    }
}

#[test]
fn test_mode_uses_test_devices_and_never_its_own_outputs() {
    let m = test_mode();
    // A test keyboard is a uinput device, so it is virtual: test configs
    // include it by rule, like any virtual keyboard.
    let kb = cabbie_keyboard("cabbie-test-c1 kbd");
    let r = rules(
        "[devices]\ninclude = [\"cabbie-test-c1 kbd\", \"cabbie-test-c1 output keyboard\"]\n",
    );
    assert_eq!(classify(&kb, &r, &m).handling, grab(false));
    let out = cabbie_keyboard("cabbie-test-c1 output keyboard");
    assert_eq!(classify(&out, &r, &m).reason, Reason::OwnOutput);
    let ptr = cabbie_pointer("cabbie-test-c1 output pointer");
    assert_eq!(classify(&ptr, &r, &m).reason, Reason::OwnOutput);
}

#[test]
fn keypad_exclusion() {
    let r = rules("[devices]\nkeypad_exclude = [\"Wireless Combo Receiver\"]\n");
    assert!(keypad_excluded(&combo_receiver(), &r));
    assert!(!keypad_excluded(&magic_keyboard(), &r));
    assert!(!keypad_excluded(&combo_receiver(), &no_rules()));
    // Keypad exclusion does not stop a grab.
    assert_eq!(
        classify(&combo_receiver(), &r, &Mode::Normal).handling,
        grab(true)
    );
}

#[test]
fn names_and_reasons_read_well() {
    assert_eq!(
        [
            Class::Keyboard,
            Class::Pointer,
            Class::Virtual,
            Class::Ignored
        ]
        .map(Class::name),
        ["keyboard", "pointer", "virtual", "ignored"]
    );
    let cases = [
        (
            Reason::OwnOutput,
            "cabbie's own output device; never grabbed",
        ),
        (
            Reason::NotUnderTestPrefix,
            "test mode: not a device this test created; never opened",
        ),
        (
            Reason::Excluded(DeviceMatch::Name("X".into())),
            "excluded by rule name \"X\"",
        ),
        (
            Reason::Virtual { bus: true },
            "virtual device (bus BUS_VIRTUAL); grabbed only if an include rule names it",
        ),
        (
            Reason::Virtual { bus: false },
            "virtual device (uinput: sysfs path under /devices/virtual/input/); grabbed only if an include rule names it",
        ),
        (
            Reason::IncludedVirtual(DeviceMatch::Uniq("u".into())),
            "virtual, included by rule uniq \"u\"",
        ),
        (
            Reason::Keyboard,
            "reports EV_KEY with letter keys and KEY_ENTER",
        ),
        (
            Reason::ComboReceiver,
            "keyboard that also reports EV_REL; its pointer events are forwarded on cabbie's pointer",
        ),
        (
            Reason::TouchKeyboard,
            "keyboard with touch axes, which cabbie cannot forward; watched like a pointer, not grabbed, unless an include rule names it",
        ),
        (
            Reason::IncludedTouchKeyboard(DeviceMatch::Name("T".into())),
            "keyboard with touch axes, included by rule name \"T\"; its touch events are dropped while grabbed",
        ),
        (
            Reason::Pointer,
            "reports EV_REL or touch axes; watched, never grabbed",
        ),
        (
            Reason::NotInput,
            "no letter keys with KEY_ENTER, and no pointer axes",
        ),
    ];
    for (reason, text) in cases {
        assert_eq!(reason.to_string(), text);
    }
}
