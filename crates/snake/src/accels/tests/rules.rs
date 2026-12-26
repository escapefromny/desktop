//! Precedence: table, GtkShortcut binding, menu attribute, dialog by
//! action then by title, the toolkit rule, none (design R3-7).

use super::*;
use crate::accels::AccelFrom;

fn from(
    keys: &AppKeys,
    action: &str,
    titles: &[&str],
    own: Option<&str>,
) -> Option<(String, AccelFrom)> {
    keys.key(&at(action), titles, own)
        .map(|k| (k.accel, k.from))
}

#[test]
fn the_table_wins_over_every_static_source() {
    let k = keys(Inputs {
        table: vec![claim("win.close-current-view", "<Primary>w")],
        bindings: vec![claim("win.close-current-view", "<Ctrl>q")],
        attributes: vec![claim("win.close-current-view", "<control>e")],
        dialog: vec![
            named("Close", "win.close-current-view", Some("<ctrl>r")),
            titled("Close", "<ctrl>t"),
        ],
        toolkit_shortcuts: false,
    });
    let got = from(&k, "win.close-current-view", &["Close"], Some("<control>y"));
    assert_eq!(got, Some(("<Primary>w".into(), AccelFrom::Table)));
}

#[test]
fn the_table_gives_keys_the_files_never_state() {
    // Nautilus: action-name-only dialog items give nothing; the table does.
    let dialog = vec![named("Show Preferences", "app.preferences", None)];
    let without = keys(Inputs {
        dialog: dialog.clone(),
        ..Default::default()
    });
    assert_eq!(
        key(&without, "app.preferences", &["Preferences"], None),
        None
    );
    let with = keys(Inputs {
        table: vec![claim("app.preferences", "<Primary>comma")],
        dialog,
        ..Default::default()
    });
    assert_eq!(
        from(&with, "app.preferences", &["Preferences"], None),
        Some(("<Primary>comma".into(), AccelFrom::Table))
    );
}

#[test]
fn table_targets_match_only_the_same_target() {
    let k = keys(Inputs {
        table: vec![(
            ActionRef::new("win.zoom", Some("in")),
            "<Primary>plus".into(),
        )],
        ..Default::default()
    });
    assert_eq!(
        k.key(&ActionRef::new("win.zoom", Some("in")), &[], None)
            .unwrap()
            .accel,
        "<Primary>plus"
    );
    assert_eq!(
        k.key(&ActionRef::new("win.zoom", Some("out")), &[], None),
        None
    );
    assert_eq!(k.key(&at("win.zoom"), &[], None), None);
}

#[test]
fn a_binding_wins_over_attributes_and_the_dialog() {
    let k = keys(Inputs {
        bindings: vec![claim("doc.find", "<Ctrl>F|slash")],
        attributes: vec![claim("doc.find", "<control>g")],
        dialog: vec![
            named("Find", "doc.find", Some("<ctrl>h")),
            titled("Find", "<ctrl>j"),
        ],
        ..Default::default()
    });
    assert_eq!(
        from(&k, "doc.find", &["Find"], Some("<control>k")),
        Some(("<Primary>f".into(), AccelFrom::GtkShortcut))
    );
    // The other sources' keys are logged as given up.
    let wins = |k2: &str| {
        k.notes()
            .iter()
            .any(|n| n.contains("binding wins over") && n.contains(k2))
    };
    assert!(wins("<Primary>g") && wins("<Primary>h"), "{:?}", k.notes());
}

#[test]
fn an_items_own_attribute_then_its_actions_attribute_elsewhere() {
    let k = keys(Inputs {
        attributes: vec![claim("win.close-current-page", "<control>w")],
        ..Default::default()
    });
    // The tab menu's Close item gives its key to an item of the same
    // action in another menu (and to L1's Close Tab).
    assert_eq!(
        from(&k, "win.close-current-page", &["Close Tab"], None),
        Some(("<Primary>w".into(), AccelFrom::MenuAttribute))
    );
    assert_eq!(
        from(&k, "win.close-current-page", &["Close"], Some("<control>w"))
            .unwrap()
            .1,
        AccelFrom::MenuAttribute
    );
    // Only the same target.
    let t = keys(Inputs {
        attributes: vec![(ActionRef::new("win.mode", Some("a")), "<control>1".into())],
        ..Default::default()
    });
    assert_eq!(
        t.key(&ActionRef::new("win.mode", Some("b")), &[], None),
        None
    );
    assert_eq!(
        t.key(&ActionRef::new("win.mode", Some("a")), &[], None)
            .unwrap()
            .accel,
        "<Primary>1"
    );
}

#[test]
fn a_dialog_item_by_action_then_by_title() {
    let k = keys(Inputs {
        dialog: vec![
            named(
                "Digital Signing",
                "doc.digital-signing",
                Some("<Ctrl><Alt>s"),
            ),
            titled("Print Current Document", "<Ctrl>P"),
        ],
        ..Default::default()
    });
    let signing = from(&k, "doc.digital-signing", &["Sign Digitally"], None);
    assert_eq!(
        signing,
        Some(("<Primary><Alt>s".into(), AccelFrom::ShortcutAction))
    );
    let print = from(&k, "doc.print", &["Print", "Print Current Document"], None);
    assert_eq!(print, Some(("<Primary>p".into(), AccelFrom::ShortcutTitle)));
    // A dialog item by action gives no key to a targeted item.
    assert_eq!(
        k.key(&ActionRef::new("doc.digital-signing", Some("x")), &[], None),
        None
    );
}

#[test]
fn agreeing_sources_report_the_strongest() {
    let k = keys(Inputs {
        attributes: vec![claim("win.show-preferences", "<control>comma")],
        dialog: vec![titled("Show preferences", "<ctrl>comma")],
        ..Default::default()
    });
    let got = from(
        &k,
        "win.show-preferences",
        &["Preferences", "show preferences"],
        Some("<control>comma"),
    );
    assert_eq!(
        got,
        Some(("<Primary>comma".into(), AccelFrom::MenuAttribute))
    );
}

#[test]
fn an_action_name_only_item_gives_no_key_and_records_a_runtime_one() {
    let k = keys(Inputs {
        dialog: vec![named("Close Window or Tab", "win.close-current-view", None)],
        ..Default::default()
    });
    assert_eq!(
        key(&k, "win.close-current-view", &["Close Window or Tab"], None),
        None
    );
    assert_eq!(
        k.runtime_title("win.close-current-view"),
        Some("Close Window or Tab")
    );
    assert_eq!(
        k.runtime_actions(),
        [("win.close-current-view", "Close Window or Tab")]
    );
    assert_eq!(k.runtime_title("win.undo"), None);
}

#[test]
fn the_toolkit_gives_app_shortcuts_its_key_when_nothing_else_does() {
    let on = keys(Inputs {
        toolkit_shortcuts: true,
        ..Default::default()
    });
    assert_eq!(
        from(&on, "app.shortcuts", &["Keyboard Shortcuts"], None),
        Some(("<Primary>question".into(), AccelFrom::Toolkit))
    );
    // Only app.shortcuts, only without a target, only with the conditions.
    assert_eq!(key(&on, "win.show-help-overlay", &[], None), None);
    assert_eq!(
        on.key(&ActionRef::new("app.shortcuts", Some("x")), &[], None),
        None
    );
    let off = keys(Inputs::default());
    assert_eq!(key(&off, "app.shortcuts", &[], None), None);
    // Another source's key for it comes first, by precedence.
    let other = keys(Inputs {
        toolkit_shortcuts: true,
        attributes: vec![claim("app.shortcuts", "<control>F1")],
        ..Default::default()
    });
    assert_eq!(
        from(&other, "app.shortcuts", &[], None),
        Some(("<Primary>F1".into(), AccelFrom::MenuAttribute))
    );
    // And a conflict among them gives none, never the toolkit's.
    let torn = keys(Inputs {
        toolkit_shortcuts: true,
        attributes: vec![
            claim("app.shortcuts", "<control>F1"),
            claim("app.shortcuts", "<control>F2"),
        ],
        ..Default::default()
    });
    assert_eq!(key(&torn, "app.shortcuts", &[], None), None);
}

#[test]
fn a_binding_never_gives_escape_to_a_frame_command() {
    let k = keys(Inputs {
        bindings: vec![
            claim("window.close", "Escape|<Ctrl>w"),
            claim("win.undo", "Escape"),
            claim("win.leave-mode", "Escape"),
        ],
        ..Default::default()
    });
    assert_eq!(
        key(&k, "window.close", &[], None).as_deref(),
        Some("<Primary>w")
    );
    assert_eq!(key(&k, "win.undo", &[], None), None);
    // Not a frame command: Escape is its real binding.
    assert_eq!(
        key(&k, "win.leave-mode", &[], None).as_deref(),
        Some("Escape")
    );
}

#[test]
fn printable_keys_from_any_source_are_not_shown() {
    let k = keys(Inputs {
        table: vec![(
            ActionRef::new("doc.sizing-mode", Some("fit-width")),
            "w".into(),
        )],
        bindings: vec![claim("doc.next", "n|<Ctrl>Page_Down")],
        attributes: vec![claim("doc.c", "c")],
        dialog: vec![titled("Location", "slash")],
        ..Default::default()
    });
    assert_eq!(
        k.key(
            &ActionRef::new("doc.sizing-mode", Some("fit-width")),
            &[],
            None
        ),
        None
    );
    assert_eq!(
        key(&k, "doc.next", &[], None).as_deref(),
        Some("<Primary>Page_Down")
    );
    assert_eq!(key(&k, "doc.c", &[], Some("c")), None);
    assert_eq!(key(&k, "win.location", &["Location"], None), None);
}
