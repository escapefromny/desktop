//! GTK3 key bindings (X1): the accelerator part of an Action key binding,
//! in the GTK syntax the extension parses, or none when it cannot be read.

use crate::atspi::gtk3::{gtk_accel, parse_key_binding};

fn accel(binding: &str) -> Option<String> {
    parse_key_binding(binding).1
}

#[test]
fn menu_item_bindings_give_their_accelerator_in_gtk_syntax() {
    assert_eq!(accel("s;<Alt>f:s;<Control>s"), Some("<Primary>s".into()));
    assert_eq!(accel("s;<Alt>f:s;<Primary>s"), Some("<Primary>s".into()));
    assert_eq!(
        accel("a;<Alt>f:a;<Control><Shift>S"),
        Some("<Primary><Shift>s".into())
    );
    // Modifier order and spelling do not matter; the output order is fixed.
    assert_eq!(accel("x;;<Shift><Ctrl>x"), Some("<Primary><Shift>x".into()));
    assert_eq!(
        accel("x;;<Super><Mod1><Control>x"),
        Some("<Primary><Alt><Super>x".into())
    );
    assert_eq!(accel("q;;<Meta>q"), Some("<Super>q".into()));
    // Keysym names keep their case; a lone function key has no modifier.
    assert_eq!(accel("h;<Alt>h:h;F1"), Some("F1".into()));
    assert_eq!(accel("z;;<Control>plus"), Some("<Primary>plus".into()));
    assert_eq!(accel("d;;<Shift>Delete"), Some("<Shift>Delete".into()));
    assert_eq!(
        accel("p;;<Control>Page_Down"),
        Some("<Primary>Page_Down".into())
    );
    // Surrounding space, and the first readable of several.
    assert_eq!(accel("n;;  <Control>n  "), Some("<Primary>n".into()));
    assert_eq!(accel("n;;<Hyper>n <Control>n"), Some("<Primary>n".into()));
}

#[test]
fn empty_and_missing_accelerators_give_none() {
    assert_eq!(parse_key_binding(""), (None, None));
    assert_eq!(
        parse_key_binding("<Alt>p"),
        (Some('p'), None),
        "a model button: mnemonic only"
    );
    assert_eq!(accel("n;<Alt>f:n;"), None);
    assert_eq!(accel("n;<Alt>f:n;   "), None);
    assert_eq!(accel("n;<Alt>f:n"), None, "no third field");
}

#[test]
fn malformed_accelerators_give_none() {
    for bad in [
        "n;;<Control",    // unclosed modifier
        "n;;<Control>",   // no key
        "n;;<Hyper>n",    // unknown modifier
        "n;;<>n",         // empty modifier
        "n;;<Control>+",  // not a keysym name
        "n;;<Control>n!", // trailing junk
        "n;;Control+N",   // not GTK syntax
        "n;;<Control>é",  // not ASCII
    ] {
        assert_eq!(accel(bad), None, "{bad:?}");
    }
    // A fourth field is not part of the accelerator.
    assert_eq!(accel("n;;<Control>n;junk"), Some("<Primary>n".into()));
}

#[test]
fn agrees_with_the_layout_tables_form() {
    for field in [
        "<Control>s",
        "<ctrl><shift>Z",
        "F11",
        "<Primary>question",
        "<Alt>Return",
        "<Control>",
        "x y",
    ] {
        assert_eq!(
            gtk_accel(field),
            crate::layout::accel::canonical(field),
            "{field:?}"
        );
    }
}
