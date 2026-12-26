//! Every row of every role table, every default output, and keyboard-type
//! resolution.

use super::*;
use cabbie_config::settings::KbtypeOverride;

/// The keys every table is checked over: the eight modifier keys, CapsLock,
/// Fn and a letter.
const KEYS: [&str; 11] = [
    "LEFTMETA",
    "RIGHTMETA",
    "LEFTALT",
    "RIGHTALT",
    "LEFTCTRL",
    "RIGHTCTRL",
    "LEFTSHIFT",
    "RIGHTSHIFT",
    "CAPSLOCK",
    "FN",
    "C",
];

/// One table: the role of each key in [`KEYS`], as a role form (`RCmd`,
/// `Option`, …; `!` after a right-hand form marks it exclusive), or `-`.
fn check(kbtype: KbType, context: Context, multi_lang: bool, expected: [&str; 11]) {
    for (name, want) in KEYS.iter().zip(expected) {
        let key = Key::from_name(name).unwrap();
        let got = role_of(kbtype, context, multi_lang, key).map(|a| {
            let form = match (a.base, a.hand) {
                (Base::Fn, _) => "Fn".to_owned(),
                (b, Hand::Left) => b.role(None).to_string(),
                (b, Hand::Right) => b.role(Some(Hand::Right)).to_string(),
            };
            if a.exclusive {
                format!("{form}!")
            } else {
                form
            }
        });
        assert_eq!(
            got.as_deref().unwrap_or("-"),
            want,
            "{kbtype} {context} multi_lang={multi_lang} {name}"
        );
    }
}

use Context::{Gui, Remote, Terminal};
use KbType::{Apple, Chromebook, Ibm, Windows};

#[rustfmt::skip]
#[test]
fn apple() {
    //            LMeta   RMeta   LAlt      RAlt       LCtrl   RCtrl    LShift   RShift    Caps Fn    C
    let off = ["Cmd", "RCmd", "Option", "ROption", "Ctrl", "RCtrl", "Shift", "RShift", "-", "Fn", "-"];
    let on = ["Cmd", "RCmd!", "Option", "ROption!", "Ctrl", "RCtrl", "Shift", "RShift", "-", "Fn", "-"];
    for ctx in [Gui, Terminal] {
        check(Apple, ctx, false, off);
        check(Apple, ctx, true, on);
    }
}

#[rustfmt::skip]
#[test]
fn windows_by_position() {
    let off = ["Option", "ROption", "Cmd", "RCmd", "Ctrl", "RCtrl", "Shift", "RShift", "-", "Fn", "-"];
    let on = ["Option", "ROption!", "Cmd", "ROption!", "Ctrl", "RCtrl", "Shift", "RShift", "-", "Fn", "-"];
    for ctx in [Gui, Terminal] {
        check(Windows, ctx, false, off);
        check(Windows, ctx, true, on);
    }
}

#[rustfmt::skip]
#[test]
fn ibm_swaps_ctrl_and_option_between_gui_and_terminal() {
    check(Ibm, Gui, false, ["-", "-", "Cmd", "RCmd", "Option", "ROption", "Shift", "RShift", "Ctrl", "Fn", "-"]);
    check(Ibm, Gui, true, ["-", "-", "Cmd", "ROption!", "Option", "ROption!", "Shift", "RShift", "Ctrl", "Fn", "-"]);
    check(Ibm, Terminal, false, ["-", "-", "Cmd", "RCmd", "Ctrl", "ROption", "Shift", "RShift", "Option", "Fn", "-"]);
    check(Ibm, Terminal, true, ["-", "-", "Cmd", "ROption!", "Ctrl", "ROption!", "Shift", "RShift", "Option", "Fn", "-"]);
}

#[rustfmt::skip]
#[test]
fn chromebook_search_key_is_ctrl_in_gui_and_option_in_terminals() {
    check(Chromebook, Gui, false, ["Ctrl", "-", "Cmd", "RCmd", "Option", "ROption", "Shift", "RShift", "-", "Fn", "-"]);
    check(Chromebook, Gui, true, ["Ctrl", "-", "Cmd", "ROption!", "Option", "ROption!", "Shift", "RShift", "-", "Fn", "-"]);
    check(Chromebook, Terminal, false, ["Option", "-", "Cmd", "RCmd", "Ctrl", "ROption", "Shift", "RShift", "-", "Fn", "-"]);
    check(Chromebook, Terminal, true, ["Option", "-", "Cmd", "ROption!", "Ctrl", "ROption!", "Shift", "RShift", "-", "Fn", "-"]);
}

#[test]
fn remote_turns_roles_off_for_every_type() {
    for &kbtype in KbType::ALL {
        for ml in [false, true] {
            check(kbtype, Remote, ml, ["-"; 11]);
        }
    }
}

#[test]
fn default_outputs_per_context() {
    let cases = [
        (Base::Cmd, Hand::Left, Some("LEFTCTRL"), Some("LEFTCTRL")),
        (Base::Cmd, Hand::Right, Some("LEFTCTRL"), Some("LEFTCTRL")),
        (Base::Option, Hand::Left, Some("LEFTALT"), Some("LEFTALT")),
        (
            Base::Option,
            Hand::Right,
            Some("RIGHTALT"),
            Some("RIGHTALT"),
        ),
        (Base::Ctrl, Hand::Left, Some("LEFTMETA"), Some("LEFTCTRL")),
        (Base::Ctrl, Hand::Right, Some("LEFTMETA"), Some("LEFTCTRL")),
        (
            Base::Shift,
            Hand::Left,
            Some("LEFTSHIFT"),
            Some("LEFTSHIFT"),
        ),
        (
            Base::Shift,
            Hand::Right,
            Some("RIGHTSHIFT"),
            Some("RIGHTSHIFT"),
        ),
        (Base::Fn, Hand::Left, None, None),
    ];
    for (base, hand, gui, terminal) in cases {
        for exclusive in [false, true] {
            let a = Assignment {
                base,
                hand,
                exclusive,
            };
            let name = |c| a.default_output(c).map(|k| k.name());
            assert_eq!(name(Gui), gui, "{a:?} gui");
            assert_eq!(name(Terminal), terminal, "{a:?} terminal");
            assert_eq!(name(Remote), None, "{a:?} remote");
        }
    }
}

#[test]
fn modmap_role_targets() {
    let a = |r, ml| Assignment::for_role(r, ml);
    assert_eq!(a(Role::Cmd, false), Assignment::new(Base::Cmd, Hand::Left));
    assert_eq!(a(Role::Cmd, true), Assignment::new(Base::Cmd, Hand::Left));
    assert_eq!(
        a(Role::RCmd, false),
        Assignment::new(Base::Cmd, Hand::Right)
    );
    assert!(a(Role::RCmd, true).exclusive);
    assert!(a(Role::ROption, true).exclusive);
    assert!(!a(Role::ROption, false).exclusive);
    assert!(!a(Role::RCtrl, true).exclusive);
    assert!(!a(Role::RShift, true).exclusive);
    assert_eq!(a(Role::Fn, true), Assignment::new(Base::Fn, Hand::Left));
    assert_eq!(a(Role::Shift, false).base, Base::Shift);
    assert_eq!(
        a(Role::LOption, false),
        Assignment::new(Base::Option, Hand::Left)
    );
}

#[test]
fn base_forms() {
    for &role in Role::ALL {
        let base = Base::of(role);
        assert_eq!(base.role(None), role.base(), "{role}");
    }
    assert_eq!(Base::Cmd.role(Some(Hand::Left)), Role::LCmd);
    assert_eq!(Base::Shift.role(Some(Hand::Right)), Role::RShift);
    assert_eq!(Base::Fn.role(Some(Hand::Right)), Role::Fn);
}

#[test]
fn modifier_keys_and_their_names() {
    for key in MODIFIER_KEYS {
        assert!(is_modifier(key));
        assert!(raw_mod(key).is_some());
        assert!(output_mod(key).is_some());
    }
    assert!(!is_modifier(Key::CAPSLOCK));
    assert_eq!(raw_mod(Key::RIGHTALT), Some(OutputMod::Alt));
    assert_eq!(output_mod(Key::RIGHTALT), Some(OutputMod::AltGr));
    assert_eq!(output_mod(Key::RIGHTMETA), Some(OutputMod::Super));
    assert_eq!(raw_mod(Key::ESC), None);
    for &m in OutputMod::ALL {
        assert_eq!(output_mod(mod_key(m)), Some(m), "{m}");
    }
}

#[test]
fn keyboard_type_resolution_order() {
    let mut s = Settings::default();
    assert_eq!(resolve_kbtype(&s, None), Apple, "PC keyboards map by label");
    assert_eq!(resolve_kbtype(&s, Some(Ibm)), Ibm);
    s.pc_layout = PcLayout::Position;
    assert_eq!(resolve_kbtype(&s, None), Windows);
    assert_eq!(resolve_kbtype(&s, Some(Chromebook)), Chromebook);
    s.kbtype_override = KbtypeOverride::Ibm;
    assert_eq!(
        resolve_kbtype(&s, Some(Chromebook)),
        Ibm,
        "the override wins"
    );
    assert_eq!(resolve_kbtype(&s, None), Ibm);
    assert_eq!(pc_kbtype(PcLayout::Label), Apple);
    assert_eq!(pc_kbtype(PcLayout::Position), Windows);
}
