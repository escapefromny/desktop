//! Conflicts give no key rather than a wrong one (r7 section 6).

use super::*;

#[test]
fn attribute_and_dialog_disagreeing_show_none() {
    // By title.
    let k = keys(Inputs {
        dialog: vec![titled("New Window", "<ctrl><alt>n")],
        ..Default::default()
    });
    assert_eq!(
        key(&k, "app.new-window", &["New Window"], Some("<Primary>n")),
        None
    );
    let why = k
        .why_none(&at("app.new-window"), &["New Window"], Some("<Primary>n"))
        .unwrap();
    assert!(
        why.contains("disagree") && why.contains("<Primary>n") && why.contains("<Primary><Alt>n"),
        "{why}"
    );
    // By action.
    let k = keys(Inputs {
        attributes: vec![claim("win.save", "<control>s")],
        dialog: vec![named("Save", "win.save", Some("<control>e"))],
        ..Default::default()
    });
    assert_eq!(key(&k, "win.save", &[], None), None);
    assert!(
        k.notes()
            .iter()
            .any(|n| n.contains("win.save: its menu attribute and dialog item disagree")),
        "{:?}",
        k.notes()
    );
}

#[test]
fn one_source_giving_an_action_several_keys_gives_none() {
    let k = keys(Inputs {
        bindings: vec![claim("doc.find", "<Ctrl>f"), claim("doc.find", "<Ctrl>g")],
        attributes: vec![
            claim("win.zoom", "<control>plus"),
            claim("win.zoom", "<control>equal"),
        ],
        dialog: vec![
            named("A", "win.a", Some("<ctrl>1")),
            named("A again", "win.a", Some("<ctrl>2")),
        ],
        ..Default::default()
    });
    assert_eq!(key(&k, "doc.find", &[], None), None);
    assert_eq!(key(&k, "win.zoom", &[], None), None);
    assert_eq!(key(&k, "win.a", &[], None), None);
    // An item's own attribute is its own claim, whatever the others say.
    assert_eq!(
        key(&k, "win.zoom", &[], Some("<control>plus")).as_deref(),
        Some("<Primary>plus")
    );
    for what in [
        "doc.find: GtkShortcut bindings disagree",
        "win.zoom: menu accel attributes disagree",
        "win.a: shortcuts dialog items disagree",
    ] {
        assert!(
            k.notes().iter().any(|n| n.starts_with(what)),
            "{what}: {:?}",
            k.notes()
        );
    }
}

#[test]
fn a_key_two_actions_claim_shows_on_neither_unless_an_items_own_attribute_names_it() {
    // Text Editor: F11 is bound to win.toggle-fullscreen and is the
    // attribute of its Fullscreen and Leave Fullscreen items.
    let k = keys(Inputs {
        bindings: vec![claim("win.toggle-fullscreen", "F11")],
        attributes: vec![
            claim("win.fullscreen", "F11"),
            claim("win.unfullscreen", "F11"),
        ],
        ..Default::default()
    });
    assert_eq!(key(&k, "win.toggle-fullscreen", &[], None), None);
    assert_eq!(key(&k, "win.fullscreen", &[], None), None);
    assert_eq!(
        key(&k, "win.fullscreen", &[], Some("F11")).as_deref(),
        Some("F11")
    );
    assert_eq!(
        key(&k, "win.unfullscreen", &[], Some("F11")).as_deref(),
        Some("F11")
    );
    assert!(
        k.notes().iter().any(|n| n.starts_with("F11: claimed by")),
        "{:?}",
        k.notes()
    );
    // A dialog title naming a key another action has is not used either.
    let k = keys(Inputs {
        attributes: vec![claim("win.close-current-page", "<control>w")],
        dialog: vec![titled("Close Window", "<ctrl>w")],
        ..Default::default()
    });
    assert_eq!(key(&k, "window.close", &["Close Window"], None), None);
    assert!(k
        .why_none(&at("window.close"), &["Close Window"], None)
        .unwrap()
        .contains("another action's"));
    // Two targets of one action are two claims.
    let k = keys(Inputs {
        attributes: vec![
            (ActionRef::new("win.mode", Some("a")), "<control>m".into()),
            (ActionRef::new("win.mode", Some("b")), "<control>m".into()),
        ],
        ..Default::default()
    });
    assert_eq!(
        k.key(&ActionRef::new("win.mode", Some("a")), &[], None),
        None
    );
}

#[test]
fn the_tables_own_keys_are_never_dropped_by_a_claim() {
    let k = keys(Inputs {
        table: vec![claim("win.close-current-view", "<Primary>w")],
        attributes: vec![claim("win.close-other", "<control>w")],
        ..Default::default()
    });
    assert_eq!(
        key(&k, "win.close-current-view", &[], None).as_deref(),
        Some("<Primary>w")
    );
    // The table's claim hides the static key another action gives it.
    assert_eq!(key(&k, "win.close-other", &[], None), None);
    assert_eq!(
        key(&k, "win.close-other", &[], Some("<control>w")).as_deref(),
        Some("<Primary>w")
    );
}

#[test]
fn a_title_is_used_only_when_its_items_agree_and_no_other_title_lists_its_key() {
    let k = keys(Inputs {
        dialog: vec![
            titled("Close", "<ctrl>w"),
            titled("Close", "<ctrl>q"),
            titled("Copy", "<ctrl>c"),
            titled("Copy", "<ctrl>c"),
            titled("Unselect all", "<ctrl><shift>a"),
            titled("Increment number at cursor", "<ctrl><shift>a"),
            titled("Open", "Return <Primary>O"),
            titled("Open With Default App", "<Primary>O <alt>Down"),
            titled("Show/Hide Hidden Files", "<Primary>H"),
        ],
        ..Default::default()
    });
    assert_eq!(k.titled(&["Close"]), None);
    assert_eq!(k.titled(&["_Copy"]).as_deref(), Some("<Primary>c"));
    assert_eq!(k.titled(&["Unselect All"]), None);
    assert_eq!(k.titled(&["Increment number at cursor"]), None);
    // "Open" is Return (its first alternative); <Primary>o is listed under
    // two titles, so "Open With Default App" gets none.
    assert_eq!(k.titled(&["Open…"]).as_deref(), Some("Return"));
    assert_eq!(k.titled(&["Open With Default App"]), None);
    // The first title that gives one.
    assert_eq!(k.titled(&["Close", "Copy"]).as_deref(), Some("<Primary>c"));
    assert_eq!(
        k.titled(&["Show/Hide Hidden Files"]).as_deref(),
        Some("<Primary>h")
    );
    for what in [
        "dialog title \"close\": its items disagree",
        "<Primary><Shift>a: listed under several dialog titles",
        "<Primary>o: listed under several",
    ] {
        assert!(
            k.notes().iter().any(|n| n.starts_with(what)),
            "{what}: {:?}",
            k.notes()
        );
    }
}

#[test]
fn why_none_is_silent_when_a_key_is_given_or_nothing_speaks() {
    let k = keys(Inputs {
        attributes: vec![claim("win.a", "<control>a")],
        ..Default::default()
    });
    assert_eq!(k.why_none(&at("win.a"), &[], None), None);
    assert_eq!(k.why_none(&at("win.b"), &[], None), None);
}
