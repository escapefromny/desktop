//! Targets, parameters and toggles.

use super::{ov, plain, stateful};
use crate::actions::value::{parameter, parse_target, toggle};
use crate::gmenu::ActionDesc;
use crate::menu::Toggle;
use zbus::zvariant::Value;

#[test]
fn targets_parse_as_the_basic_type_named() {
    assert_eq!(parse_target("s", "dark"), Some(ov("dark")));
    assert_eq!(parse_target("s", ""), Some(ov("")));
    assert_eq!(parse_target("s", "a::b"), Some(ov("a::b")));
    assert_eq!(parse_target("b", "true"), Some(ov(true)));
    assert_eq!(parse_target("b", "false"), Some(ov(false)));
    assert_eq!(parse_target("y", "7"), Some(ov(7u8)));
    assert_eq!(parse_target("n", "-3"), Some(ov(-3i16)));
    assert_eq!(parse_target("q", "3"), Some(ov(3u16)));
    assert_eq!(parse_target("i", "-42"), Some(ov(-42i32)));
    assert_eq!(parse_target("u", "42"), Some(ov(42u32)));
    assert_eq!(parse_target("x", "-9000000000"), Some(ov(-9_000_000_000i64)));
    assert_eq!(parse_target("t", "9000000000"), Some(ov(9_000_000_000u64)));
    assert_eq!(parse_target("d", "1.5"), Some(ov(1.5f64)));
}

#[test]
fn targets_that_do_not_fit_their_type_are_refused() {
    for (sig, text) in [
        ("b", "yes"), ("b", "1"), ("y", "256"), ("u", "-1"), ("i", "4.2"), ("i", ""), ("d", "pi"),
        ("as", "a"), ("v", "1"), ("(ss)", "a"), ("", "a"), ("o", "/x"),
    ] {
        assert_eq!(parse_target(sig, text), None, "{sig} {text}");
    }
}

#[test]
fn the_parameter_comes_from_the_target_when_types_fit() {
    assert_eq!(parameter(&plain(true), None), Some(None));
    assert_eq!(parameter(&stateful("s", ov("light")), Some("dark")), Some(Some(ov("dark"))));
    assert_eq!(parameter(&stateful("i", ov(1i32)), Some("2")), Some(Some(ov(2i32))));
    let no_state = ActionDesc { enabled: true, param: "u".into(), state: None };
    assert_eq!(parameter(&no_state, Some("5")), Some(Some(ov(5u32))));
}

#[test]
fn no_parameter_when_target_and_type_disagree() {
    // A target for an action that takes none.
    assert_eq!(parameter(&plain(true), Some("dark")), None);
    // A parameterized action without a target.
    assert_eq!(parameter(&stateful("s", ov("light")), None), None);
    // A target of the wrong type.
    assert_eq!(parameter(&stateful("i", ov(1i32)), Some("one")), None);
}

#[test]
fn a_boolean_state_without_target_is_a_checkmark() {
    assert_eq!(toggle(&stateful("", ov(true)), None), Some(Toggle::Check(true)));
    assert_eq!(toggle(&stateful("", ov(false)), None), Some(Toggle::Check(false)));
}

#[test]
fn a_state_with_a_target_is_a_radio_on_when_they_are_equal() {
    let mode = stateful("s", ov("dark"));
    assert_eq!(toggle(&mode, Some("dark")), Some(Toggle::Radio(true)));
    assert_eq!(toggle(&mode, Some("light")), Some(Toggle::Radio(false)));
    assert_eq!(toggle(&mode, Some("")), Some(Toggle::Radio(false)));
    let empty = stateful("s", ov(""));
    assert_eq!(toggle(&empty, Some("")), Some(Toggle::Radio(true)));
    let zoom = stateful("i", ov(2i32));
    assert_eq!(toggle(&zoom, Some("2")), Some(Toggle::Radio(true)));
    assert_eq!(toggle(&zoom, Some("3")), Some(Toggle::Radio(false)));
    // A target that does not parse as the state's type matches nothing.
    assert_eq!(toggle(&zoom, Some("two")), Some(Toggle::Radio(false)));
    // A boolean state with a target is a radio too, as in GTK.
    assert_eq!(toggle(&stateful("b", ov(true)), Some("true")), Some(Toggle::Radio(true)));
    assert_eq!(toggle(&stateful("b", ov(true)), Some("false")), Some(Toggle::Radio(false)));
}

#[test]
fn no_toggle_without_state_or_for_other_states_without_target() {
    assert_eq!(toggle(&plain(true), None), None);
    assert_eq!(toggle(&plain(true), Some("x")), None);
    assert_eq!(toggle(&stateful("s", ov("dark")), None), None);
    assert_eq!(toggle(&stateful("", ov(3i32)), None), None);
}

#[test]
fn target_text_reads_back_as_the_same_value() {
    use crate::actions::value::target_text;
    for (value, sig, text) in [
        (ov("basic"), "s", "basic"),
        (ov(""), "s", ""),
        (ov("a::b"), "s", "a::b"),
        (ov(true), "b", "true"),
        (ov(false), "b", "false"),
        (ov(7u8), "y", "7"),
        (ov(-3i16), "n", "-3"),
        (ov(3u16), "q", "3"),
        (ov(-42i32), "i", "-42"),
        (ov(42u32), "u", "42"),
        (ov(-9_000_000_000i64), "x", "-9000000000"),
        (ov(9_000_000_000u64), "t", "9000000000"),
        (ov(1.5f64), "d", "1.5"),
        (ov(0.1f64), "d", "0.1"),
    ] {
        assert_eq!(target_text(&value).as_deref(), Some(text), "{value:?}");
        assert_eq!(parse_target(sig, text), Some(value), "{sig} {text}");
    }
}

#[test]
fn targets_snake_cannot_pass_on_have_no_text() {
    use crate::actions::value::target_text;
    use zbus::zvariant::ObjectPath;
    for value in [
        ov(f64::NAN),
        ov(f64::INFINITY),
        ov((1u32, 2u32)),
        ov(vec!["a", "b"]),
        ov(ObjectPath::try_from("/x").unwrap()),
        ov(Value::new(ov(1i32))),
    ] {
        assert_eq!(target_text(&value), None, "{value:?}");
    }
}
