//! B1-7 / R3-3: an app's own item for a frame command takes the frame's
//! slot even with no key of its own; an app's window-scope close action
//! the app labels as closing the window is Close Window (L1-2).

use super::*;
use crate::frame::Convention;

fn gtk(label: &str, action: &str) -> Item {
    Item::item(label).with_source(Source::GtkAction {
        name: action.into(),
        target: None,
    })
}

fn frame_as(menus: Vec<Item>, convention: Convention) -> Frame {
    build(&FrameInput {
        app_name: "Foo".into(),
        menus,
        convention,
        ..FrameInput::default()
    })
}

/// (frame menu, slot label, the app's item label, its action).
const SLOTS: &[(&str, &str, &str, &str)] = &[
    ("file", "Close Window", "Close Window", "win.close"),
    ("app", "Preferences", "Preferences", "app.preferences"),
    ("edit", "Undo", "Undo", "win.undo"),
    ("edit", "Redo", "Redo", "win.redo"),
    ("edit", "Cut", "Cut", "win.cut"),
    ("edit", "Copy", "Copy", "win.copy"),
    ("edit", "Paste", "Paste", "win.paste"),
    ("edit", "Select All", "Select All", "win.select-all"),
    ("help", "Help", "Help", "app.help"),
];

#[test]
fn the_apps_item_takes_each_frame_slot_without_a_key() {
    for convention in [Convention::Gtk, Convention::Unknown] {
        for (key, _, label, action) in SLOTS {
            // The app's item sits in a menu of its own: it moves to the slot.
            let f = frame_as(
                vec![menu(
                    "Stuff",
                    vec![gtk(label, action), gtk("Other", "win.other")],
                )],
                convention,
            );
            let slot = find(&f, key, label);
            assert_eq!(
                slot.sources[0],
                Source::GtkAction {
                    name: action.to_string(),
                    target: None
                },
                "{label} {convention:?}"
            );
            assert_eq!(
                slot.accel, "",
                "{label}: the app gives no key, none is shown"
            );
            let n = everywhere(&f).iter().filter(|(_, l)| l == label).count();
            assert_eq!(n, 1, "{label} once: {:?}", everywhere(&f));
        }
    }
}

#[test]
fn the_apps_item_keeps_its_own_key_in_the_slot() {
    let f = frame_as(
        vec![menu(
            "Stuff",
            vec![gtk("Preferences", "app.preferences").with_accel("<Primary>comma")],
        )],
        Convention::Gtk,
    );
    assert_eq!(find(&f, "app", "Preferences").accel, "<Primary>comma");
    let f = frame_as(
        vec![menu(
            "Stuff",
            vec![gtk("Undo", "win.undo").with_accel("<Primary>z")],
        )],
        Convention::Gtk,
    );
    let undo = find(&f, "edit", "Undo");
    assert_eq!(
        (undo.accel.as_str(), undo.sources.len()),
        ("<Primary>z", 2),
        "{:?}",
        undo.sources
    );
}

#[test]
fn an_apps_close_labelled_close_window_takes_close_window() {
    for label in [
        "Close Window",
        "Close Window or Tab",
        "Close _Window or Tab",
    ] {
        let item = gtk(label, "win.close-current-view").with_accel("<Primary>w");
        let f = frame_as(
            vec![menu("Stuff", vec![item, gtk("Other", "win.other")])],
            Convention::Gtk,
        );
        let file = f.menu("k:file").unwrap();
        let close = file.items.iter().rev().find(|i| i.is_leaf()).unwrap();
        assert_eq!(
            (close.label.as_str(), close.accel.as_str()),
            (label, "<Primary>w"),
            "{label}"
        );
        assert_eq!(close.action_name(), Some("win.close-current-view"));
        assert!(
            !labels(&f, "file").contains(&"Close Window".to_string()) || label == "Close Window",
            "{:?}",
            labels(&f, "file")
        );
    }
}

#[test]
fn an_apps_close_labelled_for_a_tab_is_not_close_window_by_its_action() {
    use crate::frame::keys::{dedupe_match, Strength, CLOSE_WINDOW};
    let close =
        |label: &str, action: &str| dedupe_match(&gtk(label, action).with_accel("<Primary>w"));
    assert_eq!(
        close("Close Window or Tab", "win.close-current-view"),
        Some((CLOSE_WINDOW, Strength::Action))
    );
    // A tab's or a document's close matches only by its keystroke (K1-8),
    // and outside the window scope never by its action.
    assert_eq!(
        close("Close Tab", "win.close-current-view"),
        Some((CLOSE_WINDOW, Strength::Keys))
    );
    assert_eq!(
        close("Close document", "win.close-current-page"),
        Some((CLOSE_WINDOW, Strength::Keys))
    );
    assert_eq!(
        close("Close Window", "page.close-current"),
        Some((CLOSE_WINDOW, Strength::Twin))
    );
    // L1-2: beside GtkWindow's own close, the tab's item stays where the
    // app put it and Close Window is the window's.
    let tab = gtk("Close Tab", "win.close-current-view").with_accel("<Primary>w");
    let f = frame_as(
        vec![menu("File", vec![tab, gtk("Close Window", "window.close")])],
        Convention::Gtk,
    );
    let file = labels(&f, "file");
    assert!(
        file.contains(&"Close Tab".to_string()) && file.contains(&"Close Window".to_string()),
        "{file:?}"
    );
    assert_eq!(
        find(&f, "file", "Close Window").action_name(),
        Some("window.close")
    );
    assert_eq!(find(&f, "file", "Close Window").accel, "");
}
