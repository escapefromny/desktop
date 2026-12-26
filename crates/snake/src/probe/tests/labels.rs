//! Reading the dialog's printed keys back as accelerators.

use super::super::labels::{accel, first};

#[test]
fn every_key_the_research_saw_reads_back() {
    // r7 sections 2 and 9: the labels the five apps' dialogs show.
    let seen = [
        ("Ctrl+W", "<Primary>w"),
        ("Ctrl+Q", "<Primary>q"),
        ("Ctrl+N", "<Primary>n"),
        ("Ctrl+T", "<Primary>t"),
        ("Ctrl+Z", "<Primary>z"),
        ("Shift+Ctrl+Z", "<Primary><Shift>z"),
        ("Shift+Ctrl+T", "<Primary><Shift>t"),
        ("Ctrl+,", "<Primary>comma"),
        ("Ctrl+?", "<Primary>question"),
        ("Ctrl+Page Up", "<Primary>Page_Up"),
        ("Shift+Ctrl+Page Up", "<Primary><Shift>Page_Up"),
        ("Shift+Ctrl+Page Down", "<Primary><Shift>Page_Down"),
        ("F1", "F1"),
        ("F9", "F9"),
        ("F10", "F10"),
        ("F11", "F11"),
        ("Shift+F10", "<Shift>F10"),
        ("Alt+Left", "<Alt>Left"),
        ("Ctrl++", "<Primary>plus"),
        ("Ctrl+-", "<Primary>minus"),
        ("Ctrl+0", "<Primary>0"),
        ("Ctrl+.", "<Primary>period"),
        ("Ctrl+O", "<Primary>o"),
        ("Ctrl+I", "<Primary>i"),
        ("Ctrl+Alt+S", "<Primary><Alt>s"),
        ("Ctrl+Alt+O", "<Primary><Alt>o"),
        ("Return", "Return"),
        ("Alt+Return", "<Alt>Return"),
        ("Delete", "Delete"),
        ("Escape", "Escape"),
    ];
    for (label, want) in seen {
        assert_eq!(accel(label).as_deref(), Ok(want), "{label}");
    }
}

#[test]
fn characters_named_and_spelled_keys_read_back() {
    let cases = [
        ("Super+A", "<Super>a"),
        ("Shift+Alt+Super+Ctrl+X", "<Primary><Shift><Alt><Super>x"),
        ("Space", "space"),
        ("Ctrl+Space", "<Primary>space"),
        ("Ctrl+Backslash", "<Primary>backslash"),
        ("/", "slash"),
        ("~", "asciitilde"),
        ("Ctrl+[", "<Primary>bracketleft"),
        ("Ctrl+=", "<Primary>equal"),
        ("+", "plus"),
        ("KP Divide", "KP_Divide"),
        ("Ctrl+Page_Up", "<Primary>Page_Up"),
        ("Num Lock", "Num_Lock"),
    ];
    for (label, want) in cases {
        assert_eq!(accel(label).as_deref(), Ok(want), "{label}");
    }
}

#[test]
fn what_is_not_one_accelerator_a_table_holds_is_refused() {
    for label in [
        "",
        "Meta+X",
        "Hyper+X",
        "Ctrl+Meta+X",
        "Ctrl+⏎",
        "Alt+←",
        "Mod2+X",
        "Ctrl+",
        "Alt 0 ⋯ 8",
        "Alt+0…8",
        "No Shortcut!",
        "Page  Up",
        " Page",
    ] {
        assert!(
            accel(label).is_err(),
            "{label:?} read as {:?}",
            accel(label)
        );
    }
}

#[test]
fn the_first_of_several_alternatives_is_taken() {
    let cases = [
        ("Return Ctrl+O", 2, "Return"),
        ("Ctrl+O Alt+Down", 2, "<Primary>o"),
        ("F5 Shift+F5", 2, "F5"),
        ("F5 Ctrl+R", 2, "F5"),
        ("Ctrl+Page Up Ctrl+Page Down", 2, "<Primary>Page_Up"),
        ("Ctrl+I Alt+Return", 2, "<Primary>i"),
        ("Ctrl+F /", 2, "<Primary>f"),
        ("Ctrl+Page Up", 1, "<Primary>Page_Up"),
        ("Shift+Ctrl+Z", 1, "<Primary><Shift>z"),
        ("Ctrl+N Ctrl+T F1", 3, "<Primary>n"),
    ];
    for (label, count, want) in cases {
        assert_eq!(first(label, count), Ok(Some(want.to_string())), "{label}");
    }
}

#[test]
fn a_label_with_no_alternative_shows_no_key() {
    assert_eq!(first("No Shortcut", 0), Ok(None));
    assert_eq!(first("", 0), Ok(None));
}

#[test]
fn a_label_that_does_not_split_into_its_alternatives_is_not_read() {
    // Too few words, a range, and spacing GTK never prints.
    assert!(first("Ctrl+W", 2).is_err());
    assert!(first("Alt 0 ⋯ 8", 1).is_err());
    assert!(first("Ctrl+W  Ctrl+Q", 2).is_err());
    assert!(first("Meta+W", 1).is_err());
    // Two cuts that disagree on the first key: never guessed.
    let e = first("Ctrl+Page Up Down", 2).unwrap_err();
    assert!(e.contains("several ways"), "{e}");
}
