//! K1-7: an item with the baseline's keystroke and label (a twin) goes only
//! when it is a true duplicate of the item in the baseline's place (design.md,
//! K1-1): never when that item is a different command with its own action,
//! label or keystroke. And a keystroke alone moves no item where there is no
//! baseline to replace (K1-8).

use super::*;

#[test]
fn a_close_tab_labelled_close_stays_beside_the_apps_close_window() {
    let menus = vec![menu(
        "File",
        vec![
            gm("Close", "win.close-tab").with_accel("<Primary>w"),
            gm("Close Window", "win.close-window").with_accel("<Primary><Shift>w"),
        ],
    )];
    let f = frame(menus);
    assert_eq!(labels(&f, "file"), ["Close", "—", "Close Window"]);
    assert_eq!(render_ids(&f, "file"), ["g:win.close-tab", "", "g:win.close-window"]);
}

#[test]
fn a_twin_in_another_menu_stays_when_the_winner_is_another_command() {
    let menus = vec![
        menu("File", vec![gm("Close Window", "win.close-window").with_accel("<Primary><Shift>w")]),
        menu("Tab", vec![gm("New", "win.new-tab"), gm("Close", "win.close-page").with_accel("<Primary>w")]),
    ];
    let f = frame(menus);
    // The Tab menu votes File (new-tab), so its items merge there.
    assert_eq!(labels(&f, "file"), ["New", "Close", "—", "Close Window"]);
    assert_eq!(render_ids(&f, "file"), ["g:win.new-tab", "g:win.close-page", "", "g:win.close-window"]);
}

#[test]
fn a_second_redo_with_its_own_action_and_keystroke_stays() {
    let menus = vec![menu(
        "Edit",
        vec![
            gm("Redo", "win.redo").with_accel("<Primary><Shift>z"),
            gm("Redo", "doc.redo-alt").with_accel("<Primary>y"),
        ],
    )];
    let f = frame(menus);
    assert_eq!(labels(&f, "edit"), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Redo"]);
    assert_eq!(render_ids(&f, "edit").last().unwrap(), "g:doc.redo-alt");
}

#[test]
fn a_twin_goes_when_the_winner_shows_its_keystroke_and_label() {
    // The winner has the same label and shows the same keystroke: its own
    // (Copy) or the baseline's, since it has none (Undo).
    let menus = vec![menu(
        "Edit",
        vec![
            gm("Undo", "win.undo"),
            keys("Undo", "<Primary>z"),
            gm("Copy", "win.copy").with_accel("<Primary>c"),
            dm("_Copy", 3).with_accel("Ctrl+C"),
        ],
    )];
    let f = frame(menus);
    assert_eq!(labels(&f, "edit"), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All"]);
    assert_eq!(render_ids(&f, "edit")[0], "g:win.undo");
    assert_eq!(render_ids(&f, "edit")[4], "g:win.copy");
}

#[test]
fn a_twin_with_another_label_than_the_winner_stays() {
    // "Undo Typing" (win.undo) wins; the curated "Undo" ^Z has another label,
    // so it is not the same command by the K1-1 rule and stays.
    let menus = vec![menu("Edit", vec![gm("Undo Typing", "win.undo"), keys("Undo", "<Primary>z")])];
    let f = frame(menus);
    assert_eq!(labels(&f, "edit")[0], "Undo Typing");
    assert_eq!(labels(&f, "edit").last().unwrap(), "Undo");
}

/// K1-8: Preferences has no baseline item, so its keystroke alone matches
/// nothing; an unrelated item bound to Ctrl+, stays in its menu.
#[test]
fn a_keystroke_alone_never_moves_an_item_into_preferences() {
    let menus = vec![menu("Tools", vec![dm("Zoom Out", 1).with_accel("Ctrl+,"), dm("Frob", 2)])];
    let f = frame(menus);
    assert_eq!(labels(&f, "other:0"), ["Zoom Out", "Frob"]);
    assert_eq!(labels(&f, "app")[0], "[hide-app]");
    assert_eq!(crate::frame::keys::dedupe_match(&keys("Zoom Out", "<Primary>comma")), None);
    // Its label, or label and keystroke, still place Preferences in AppName.
    let f = frame(vec![menu("Tools", vec![dm("Preferences", 1), dm("Frob", 2)])]);
    assert_eq!(labels(&f, "app")[0], "Preferences");
    let f = frame(vec![menu("Tools", vec![keys("Preferences", "<Primary>comma"), dm("Frob", 2)])]);
    assert_eq!(labels(&f, "app")[0], "Preferences");
    // A command with a baseline still takes a keystroke-only match (Quit),
    // which merges into the builtin Quit (R3-3).
    let f = frame(vec![menu("Tools", vec![dm("Leave", 3).with_accel("Ctrl+Q"), dm("Frob", 2)])]);
    assert_eq!(labels(&f, "app").last().unwrap(), "[quit-app]");
    assert_eq!(labels(&f, "other:0"), ["Frob"]);
}

/// K1-10: an item in a baseline's place that shows its own, different
/// keystroke gets no baseline keystroke as a fallback, whatever matched it.
#[test]
fn an_action_match_with_its_own_keystroke_gets_no_baseline_fallback() {
    let menus = vec![menu(
        "File",
        vec![
            gm("Close", "win.close-tab").with_accel("<Primary>w"),
            gm("Close Window", "win.close-window").with_accel("<Primary><Shift>w"),
        ],
    )];
    let f = frame(menus);
    let close = find(&f, "file", "Close Window");
    assert_eq!(close.sources, vec![Source::GMenu { action: "win.close-window".into(), target: None }]);
    assert_eq!(close.accel, "<Primary><Shift>w");
    // A twin with another keystroke of the command's (Redo, Ctrl+Y) too.
    let f = frame(vec![menu("Edit", vec![keys("Redo", "<Primary>y")])]);
    assert_eq!(find(&f, "edit", "Redo").sources, vec![Source::Keys { accel: "<Primary>y".into() }]);
    // With no keystroke of its own, or the baseline's, it keeps the fallback.
    let f = frame(vec![menu("Edit", vec![gm("Undo", "win.undo"), gm("Redo", "win.redo").with_accel("<Primary><Shift>z")])]);
    let undo = Source::GMenu { action: "win.undo".into(), target: None };
    assert_eq!(find(&f, "edit", "Undo").sources, vec![undo, Source::Keys { accel: "<Primary>z".into() }]);
    assert_eq!(find(&f, "edit", "Redo").sources.len(), 2);
}

/// L1-2: a baseline keystroke another app item shows is that item's: the
/// item in the baseline's place, with no keystroke of its own, neither shows
/// nor runs it.
#[test]
fn a_baseline_keystroke_another_item_shows_is_not_the_winners_fallback() {
    let menus = vec![menu(
        "File",
        vec![gm("Close Tab", "win.close-tab").with_accel("<Primary>w"), gm("Close Window", "win.close-window")],
    )];
    let f = frame(menus);
    let close = find(&f, "file", "Close Window");
    assert_eq!(close.sources, vec![Source::GMenu { action: "win.close-window".into(), target: None }]);
    assert_eq!(close.accel, "");
    assert_eq!(find(&f, "file", "Close Tab").accel, "<Primary>w");
    // Nested in a submenu counts too.
    let menus = vec![menu("Edit", vec![gm("Undo", "win.undo"), menu("More", vec![keys("Undo Typing", "<Primary>z")])])];
    assert_eq!(find(&frame(menus), "edit", "Undo").sources, vec![Source::GMenu { action: "win.undo".into(), target: None }]);
    // Nobody else shows it: the fallback stays (a source, not shown: R2-1).
    let f = frame(vec![menu("File", vec![gm("Close Window", "win.close-window")])]);
    let close = find(&f, "file", "Close Window");
    assert_eq!(close.keystroke(), Some("<Primary>w"));
    assert_eq!(close.accel, "");
}
