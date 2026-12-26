//! The keystroke convention (R2-2, B1-4): an app snake knows nothing about
//! gets no keystroke guesses; the shell's Close Window; a placeholder row
//! in a frame menu left empty. A known app keeps phase 1's frame, subject
//! to R2-1.

use super::*;
use crate::frame::{Convention, NO_ITEMS};

fn unknown(menus: Vec<Item>, homepage: Option<&str>) -> Frame {
    build(&FrameInput {
        app_name: "Warp".into(),
        menus,
        homepage: homepage.map(Into::into),
        convention: Convention::Unknown,
        ..FrameInput::default()
    })
}

fn sources_everywhere(f: &Frame) -> Vec<Source> {
    fn walk(items: &[Item], out: &mut Vec<Source>) {
        for i in items {
            out.extend(i.sources.iter().cloned());
            walk(&i.children, out);
        }
    }
    let mut out = vec![];
    for m in &f.menus {
        walk(&m.items, &mut out);
    }
    out
}

#[test]
fn an_unknown_app_with_nothing_gets_no_keystroke_items_and_placeholders() {
    let f = unknown(vec![], None);
    assert_eq!(
        f.keys(),
        ["app", "file", "edit", "view", "window", "help"],
        "the frame stays fixed"
    );
    assert_eq!(
        labels(&f, "app"),
        [
            "[hide-app]",
            "[hide-others]",
            "[show-all]",
            "[app-extension]",
            "—",
            "[quit-app]"
        ]
    );
    assert_eq!(labels(&f, "file"), ["[close-window]"]);
    assert_eq!(labels(&f, "edit"), [NO_ITEMS]);
    assert_eq!(labels(&f, "view"), ["[fullscreen]"]);
    assert_eq!(labels(&f, "window"), ["[window-management]"]);
    assert_eq!(labels(&f, "help"), [NO_ITEMS]);
    assert!(
        sources_everywhere(&f).is_empty(),
        "{:?}",
        sources_everywhere(&f)
    );
    // Close Window is the shell's: no accelerator, no keystroke.
    let close = &f.menu("k:file").unwrap().items[0];
    assert_eq!(
        (close.label.as_str(), close.accel.as_str()),
        ("Close Window", "")
    );
    let wire = &f.render("k:file", &Exported).unwrap()[0];
    assert_eq!(
        (
            wire.item_type.as_str(),
            wire.builtin.as_str(),
            wire.accel.as_str()
        ),
        ("builtin", "close-window", "")
    );
}

#[test]
fn the_placeholder_is_one_disabled_row_that_runs_nothing() {
    assert_eq!(NO_ITEMS, "No Items");
    let rows = unknown(vec![], None).render("k:edit", &Exported).unwrap();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(
        (row.label.as_str(), row.item_type.as_str(), row.enabled),
        (NO_ITEMS, "item", false)
    );
    assert!(
        row.id.is_empty() && row.action.is_empty() && row.accel.is_empty() && row.url.is_empty()
    );
    assert!(row.exec.is_empty() && row.fallback_keys.is_empty());
}

#[test]
fn an_unknown_apps_homepage_or_help_fills_help() {
    assert_eq!(
        labels(&unknown(vec![], Some("https://warp.dev")), "help"),
        ["Homepage"]
    );
    let f = unknown(vec![menu("Help", vec![dm("Help", 9)])], None);
    assert_eq!(labels(&f, "help"), ["Help"]);
    assert_eq!(
        find(&f, "help", "Help").sources,
        [Source::Dbusmenu { id: 9 }]
    );
}

#[test]
fn an_unknown_apps_own_items_fill_their_slots_with_their_own_accels_only() {
    let f = unknown(
        vec![
            menu(
                "File",
                vec![
                    dm("Close Window", 4).with_accel("Ctrl+Shift+W"),
                    dm("Export", 5),
                ],
            ),
            menu(
                "Edit",
                vec![dm("Copy", 1).with_accel("Ctrl+C"), dm("Paste", 2)],
            ),
        ],
        None,
    );
    // The app's Close Window replaces the shell's.
    assert_eq!(labels(&f, "file"), ["Export", "—", "Close Window"]);
    assert_eq!(
        find(&f, "file", "Close Window").sources,
        [Source::Dbusmenu { id: 4 }]
    );
    assert_eq!(labels(&f, "edit"), ["Copy", "Paste"]);
    // No baseline keystroke fallback on the app's items.
    assert_eq!(
        find(&f, "edit", "Copy").sources,
        [Source::Dbusmenu { id: 1 }]
    );
    assert_eq!(
        find(&f, "edit", "Paste").sources,
        [Source::Dbusmenu { id: 2 }]
    );
    let rows = f.render("k:edit", &Exported).unwrap();
    assert_eq!(
        (rows[0].accel.as_str(), rows[1].accel.as_str()),
        ("Ctrl+C", "")
    );
    // Help has nothing of the app's: only it shows the placeholder.
    let empty: Vec<_> = everywhere(&f)
        .into_iter()
        .filter(|(_, l)| l == NO_ITEMS)
        .collect();
    assert_eq!(empty, [("help".to_string(), NO_ITEMS.to_string())]);
}

#[test]
fn an_unknown_app_keeps_both_of_two_same_label_items() {
    // Without baselines a winner is compared as it is: an item with the
    // baseline's key beside one with none is not its duplicate.
    let f = unknown(
        vec![menu(
            "Edit",
            vec![dm("Copy", 1), dm("Copy", 2).with_accel("Ctrl+C")],
        )],
        None,
    );
    // The first takes Copy's place; the other stays among the app's items.
    assert_eq!(labels(&f, "edit"), ["Copy", "—", "Copy"]);
}

#[test]
fn a_known_app_keeps_phase_one_baselines_shown_only_when_they_run() {
    let f = frame(vec![menu("Edit", vec![gm("Undo", "win.undo")])]);
    assert_eq!(labels(&f, "file"), ["Close Window"]);
    assert_eq!(
        find(&f, "file", "Close Window").sources,
        [Source::Keys {
            accel: "<Primary>w".into()
        }]
    );
    assert_eq!(
        labels(&f, "edit"),
        ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All"]
    );
    assert_eq!(labels(&f, "help"), ["Help"]);
    let rows = f.render("k:edit", &Exported).unwrap();
    // Undo: the app's action runs it, the Ctrl+Z fallback is not shown.
    assert_eq!(
        (rows[0].id.as_str(), rows[0].accel.as_str()),
        ("g:win.undo", "")
    );
    // Redo: a keystroke item shows the keystroke it sends.
    assert_eq!(
        (rows[1].id.as_str(), rows[1].accel.as_str()),
        ("", "<Primary><Shift>z")
    );
    assert!(!everywhere(&f)
        .iter()
        .any(|(_, l)| l == NO_ITEMS || l == "[close-window]"));
}

#[test]
fn convention_defaults_to_the_known_frame() {
    assert_eq!(FrameInput::default().convention, Convention::Gtk);
}
