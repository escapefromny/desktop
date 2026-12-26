use super::*;

mod errors;

fn input(text: &str) -> InputCombo {
    text.parse()
        .unwrap_or_else(|e| panic!("{text:?} rejected: {e}"))
}

fn output(text: &str) -> OutputChord {
    text.parse()
        .unwrap_or_else(|e| panic!("{text:?} rejected: {e}"))
}

fn input_err(text: &str) -> ChordError {
    text.parse::<InputCombo>().expect_err(text)
}

fn output_err(text: &str) -> ChordError {
    text.parse::<OutputChord>().expect_err(text)
}

fn key(name: &str) -> Key {
    Key::from_name(name).unwrap()
}

#[test]
fn input_roles_and_key() {
    let combo = input("Shift-Cmd-T");
    assert_eq!(combo.key, key("T"));
    assert_eq!(combo.roles, Roles::EMPTY.with(Role::Shift).with(Role::Cmd));
    assert_eq!(input("Enter").roles, Roles::EMPTY);
    assert_eq!(input("Enter").key, Key::ENTER);
}

#[test]
fn every_role_parses_and_displays() {
    for &role in Role::ALL {
        let combo = input(&format!("{role}-A"));
        assert_eq!(combo.roles, Roles::EMPTY.with(role));
        assert_eq!(combo.to_string(), format!("{role}-A"));
    }
    for set in [
        "Cmd-Option-Ctrl-Shift-Fn-Z",
        "LCmd-LOption-LCtrl-LShift-Z",
        "RCmd-ROption-RCtrl-RShift-Z",
        "LCmd-ROption-Ctrl-RShift-Z",
    ] {
        assert_eq!(input(set).roles.len(), set.matches('-').count(), "{set}");
    }
}

#[test]
fn every_output_modifier_parses_and_displays() {
    for &m in OutputMod::ALL {
        let chord = output(&format!("{m}-Space"));
        assert_eq!(chord.mods, Mods::EMPTY.with(m));
        assert_eq!(chord.to_string(), format!("{m}-SPACE"));
    }
}

#[test]
fn modifier_order_does_not_matter() {
    let a = input("Shift-Option-Cmd-I");
    for text in [
        "Cmd-Option-Shift-I",
        "Option-Shift-Cmd-I",
        "Cmd-Shift-Option-I",
    ] {
        assert_eq!(input(text), a, "{text}");
    }
    assert_eq!(a.to_string(), "Cmd-Option-Shift-I");
    assert_eq!(output("Shift-Ctrl-Space"), output("Ctrl-Shift-Space"));
    assert_eq!(output("Shift-Ctrl-Space").to_string(), "Ctrl-Shift-SPACE");
}

#[test]
fn names_ignore_ascii_case() {
    assert_eq!(input("cmd-shift-t"), input("Cmd-Shift-T"));
    assert_eq!(input("CMD-comma"), input("Cmd-Comma"));
    assert_eq!(output("ctrl-altgr-e"), output("Ctrl-AltGr-E"));
    assert_eq!(input("rcmd-a").roles, Roles::EMPTY.with(Role::RCmd));
}

#[test]
fn either_left_and_right_forms_are_distinct() {
    let forms = ["Cmd-A", "LCmd-A", "RCmd-A"].map(input);
    assert_ne!(forms[0], forms[1]);
    assert_ne!(forms[1], forms[2]);
    assert_ne!(forms[0], forms[2]);
    assert_eq!(input("loption-a").roles, Roles::EMPTY.with(Role::LOption));
}

#[test]
fn role_base_and_side() {
    use super::Side;
    assert_eq!(
        (Role::LCmd.base(), Role::LCmd.side()),
        (Role::Cmd, Side::Left)
    );
    assert_eq!(
        (Role::ROption.base(), Role::ROption.side()),
        (Role::Option, Side::Right)
    );
    assert_eq!(
        (Role::Shift.base(), Role::Shift.side()),
        (Role::Shift, Side::Either)
    );
    assert_eq!((Role::Fn.base(), Role::Fn.side()), (Role::Fn, Side::Either));
    for &r in Role::ALL {
        assert_eq!(r.base().side(), Side::Either, "{r}");
        assert!(r.name().ends_with(r.base().name()), "{r}");
    }
    assert_eq!(Role::ALL.len(), 13);
}

#[test]
fn fn_is_a_role_before_the_key_and_a_key_last() {
    let combo = input("Fn-F1");
    assert_eq!(combo.roles, Roles::EMPTY.with(Role::Fn));
    assert_eq!(combo.key, key("F1"));
    let bare = input("Fn");
    assert_eq!(bare.roles, Roles::EMPTY);
    assert_eq!(bare.key, key("FN"));
}

#[test]
fn sets_behave_as_sets() {
    let mut roles = Roles::EMPTY;
    assert!(roles.is_empty());
    assert!(roles.insert(Role::Cmd));
    assert!(!roles.insert(Role::Cmd));
    assert_eq!(roles.len(), 1);
    assert!(roles.remove(Role::Cmd));
    assert!(!roles.remove(Role::Cmd));
    assert_eq!(Roles::all().len(), Role::ALL.len());
    assert_eq!(
        format!("{:?}", Mods::EMPTY.with(OutputMod::Alt)),
        "{\"Alt\"}"
    );
}
