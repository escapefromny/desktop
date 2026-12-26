//! Reading accelerator text (r7 section 5).

use crate::accels::token::{all, is_escape, key, printable_unmodified};
use crate::layout::accel::canonical;

#[test]
fn the_first_alternative_that_survives_is_the_key() {
    // Dialog lists separate alternatives with spaces, triggers with `|`.
    assert_eq!(key("<Primary>F slash").as_deref(), Some("<Primary>f"));
    assert_eq!(
        key("<Ctrl>F|slash|KP_Divide").as_deref(),
        Some("<Primary>f")
    );
    assert_eq!(key("F5 <Primary>R").as_deref(), Some("F5"));
    assert_eq!(key("Return <Primary>O").as_deref(), Some("Return"));
    // A printable first alternative gives way to the next one.
    assert_eq!(key("slash <Primary>f").as_deref(), Some("<Primary>f"));
    assert_eq!(key("  ").as_deref(), None);
}

#[test]
fn ranges_and_unknown_modifiers_never_survive() {
    assert_eq!(key("<alt>0...8"), None);
    assert_eq!(key("<alt>0…8"), None);
    assert_eq!(key("<alt>0...8 <alt>9").as_deref(), Some("<Alt>9"));
    for bad in [
        "<Meta>s",
        "<meta>s",
        "<Hyper>s",
        "<Release>s",
        "<Primary><Release>z",
        "<Ctrl>+",
        "<Ctrl>,",
        "never",
        "never|never",
    ] {
        assert_eq!(key(bad), None, "{bad}");
    }
}

#[test]
fn meta_is_not_super() {
    // Before B1-7 `<Meta>` read as Super, naming a key the app never binds.
    assert_eq!(canonical("<Meta>s"), None);
    assert_eq!(canonical("<Super>s").as_deref(), Some("<Super>s"));
    assert_eq!(canonical("<Meta>s <Super>t").as_deref(), Some("<Super>t"));
}

#[test]
fn modifier_spellings_and_case_normalize() {
    for (text, want) in [
        ("<primary>o", "<Primary>o"),
        ("<Control>O", "<Primary>o"),
        ("<ctrl><shift>z", "<Primary><Shift>z"),
        ("<Shift><Ctrl>Z", "<Primary><Shift>z"),
        ("<alt>Left", "<Alt>Left"),
        ("<mod1>w", "<Alt>w"),
        ("<ctrl>question", "<Primary>question"),
        ("<Primary>Page_Up", "<Primary>Page_Up"),
    ] {
        assert_eq!(key(text).as_deref(), Some(want), "{text}");
    }
}

#[test]
fn unmodified_printable_keys_are_never_shown() {
    for k in [
        "w",
        "c",
        "slash",
        "asciitilde",
        "KP_Divide",
        "space",
        "<Shift>a",
        "comma",
    ] {
        assert!(printable_unmodified(&canonical(k).unwrap()), "{k}");
        assert_eq!(key(k), None, "{k}");
    }
    for k in [
        "F1",
        "F11",
        "Delete",
        "Return",
        "Escape",
        "<Alt>Left",
        "<Primary>w",
        "<Super>a",
        "XF86Back",
        "Page_Down",
    ] {
        assert!(!printable_unmodified(&canonical(k).unwrap()), "{k}");
        assert!(key(k).is_some(), "{k}");
    }
}

#[test]
fn every_listed_alternative_is_kept_for_comparing_titles() {
    assert_eq!(
        all("<Primary>O <alt>Down slash"),
        ["<Primary>o", "<Alt>Down", "slash"]
    );
    assert_eq!(all("<alt>0...8"), Vec::<String>::new());
}

#[test]
fn escape_is_recognized_with_or_without_modifiers() {
    assert!(is_escape("Escape") && is_escape("<Shift>Escape"));
    assert!(!is_escape("<Primary>w") && !is_escape("F1"));
}
