//! K1-1: dedupe drops only true duplicates. A match by keystroke or label
//! may replace a baseline item but never drops or moves another app item.

use super::*;
use crate::frame::keys::{dedupe_match, same_command, Strength};

/// Every leaf label under `items`, depth first.
pub(super) fn leaves(items: &[Item]) -> Vec<String> {
    let mut out = vec![];
    for item in items {
        match item.kind {
            Kind::Item => out.push(item.label.clone()),
            Kind::Submenu => out.extend(leaves(&item.children)),
            _ => {}
        }
    }
    out
}

/// Every leaf label in the frame, with its menu's key.
fn frame_leaves(f: &Frame) -> Vec<(String, String)> {
    f.menus.iter().flat_map(|m| leaves(&m.items).into_iter().map(|l| (m.key.clone(), l))).collect()
}

/// Asserts that each leaf of `menus` is in the frame, as often as in `menus`.
pub(super) fn assert_nothing_lost(menus: &[Item], f: &Frame) {
    let mut shown: Vec<String> = frame_leaves(f).into_iter().map(|(_, l)| l).collect();
    for label in leaves(menus) {
        let at = shown.iter().position(|l| *l == label);
        assert!(at.is_some(), "{label:?} lost; frame: {:?}", frame_leaves(f));
        shown.remove(at.unwrap());
    }
}

#[test]
fn the_legacy_chrome_menu_loses_no_item() {
    // The Chrome config as shipped before M1 converted it to format 2 (a
    // fixture now; curated.rs runs the converted one through the frame).
    let menus = crate::config::tests::menus(crate::config::tests::LEGACY_CHROME);
    let f = build(&FrameInput { app_name: "Google Chrome".into(), menus: menus.clone(), layout: vec![], homepage: None, ..FrameInput::default() });

    assert_nothing_lost(&menus, &f);
    assert_eq!(
        labels(&f, "file"),
        ["New Tab", "New Window", "New Incognito Window", "—", "Open File", "—", "Close Tab", "—", "Print", "—", "Close Window"]
    );
    // Close Window keeps Chrome's own keystroke; the baseline's Ctrl+W is
    // Close Tab in Chrome, so it is not added as a fallback.
    let close = find(&f, "file", "Close Window");
    assert_eq!(close.sources, vec![Source::Keys { accel: "<Primary><Shift>w".into() }]);
    assert_eq!(find(&f, "file", "Close Tab").sources, vec![Source::Keys { accel: "<Primary>w".into() }]);
    // The standard commands still land in their places.
    assert_eq!(labels(&f, "app")[0], "About Google Chrome");
    assert_eq!(labels(&f, "edit")[..7], ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All"]);
    assert_eq!(labels(&f, "view").last().unwrap(), "Fullscreen");
}

#[test]
fn gmenu_close_tab_stays_beside_the_apps_close_window() {
    let menus = vec![menu(
        "File",
        vec![
            gm("Close Tab", "win.close-tab").with_accel("<Primary>w"),
            gm("Close Window", "win.close-window").with_accel("<Primary><Shift>w"),
        ],
    )];
    let f = frame(menus.clone());
    assert_nothing_lost(&menus, &f);
    assert_eq!(labels(&f, "file"), ["Close Tab", "—", "Close Window"]);
    assert_eq!(render_ids(&f, "file"), ["g:win.close-tab", "", "g:win.close-window"]);
}

#[test]
fn a_keystroke_match_alone_replaces_the_baseline_when_nothing_better_matches() {
    let f = frame(vec![menu("File", vec![gm("New", "app.new"), gm("Close Tab", "win.close-tab").with_accel("<Primary>w")])]);
    assert_eq!(labels(&f, "file"), ["New", "—", "Close Tab"]);
}

#[test]
fn app_close_labelled_close_is_not_close_window() {
    let f = frame(vec![menu("File", vec![gm("Save", "app.save"), gm("Close", "app.close").with_accel("<Primary>w")])]);
    assert_eq!(labels(&f, "file"), ["Save", "Close", "—", "Close Window"]);
    assert_eq!(find(&f, "file", "Close Window").provenance, "baseline");
    assert_eq!(dedupe_match(&gm("Close", "app.close")), None);
    assert_eq!(dedupe_match(&gm("Close Window", "tab.close")), None);
    // A dbusmenu or curated "Close" has no action to say otherwise.
    assert_eq!(dedupe_match(&dm("Close", 1)), Some(("close-window", Strength::Label)));
}

#[test]
fn two_different_app_items_for_one_command_both_stay() {
    // Different actions, labels and keystrokes: only the first moves (and
    // merges into the builtin Quit, R3-3); the other stays where it was.
    let f = frame(vec![
        menu("File", vec![gm("Quit", "app.quit")]),
        menu("Edit", vec![dm("Quit Everything", 4).with_accel("Ctrl+Shift+Q"), gm("Find", "win.find")]),
    ]);
    assert_eq!(labels(&f, "app").last().unwrap(), "[quit-app]");
    assert_eq!(labels(&f, "edit")[8..], ["Quit Everything", "Find"]);
}

#[test]
fn the_strongest_match_wins_whatever_comes_first() {
    let f = frame(vec![menu(
        "Edit",
        vec![keys("Undo Typing", "<Primary>z"), keys("Undo", "<Primary>z"), gm("Undo", "win.undo")],
    )]);
    // win.undo is the action match; the curated Undo has its keystroke and
    // label (a duplicate); Undo Typing has only the keystroke and stays.
    assert_eq!(labels(&f, "edit"), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Undo Typing"]);
    assert_eq!(render_ids(&f, "edit")[0], "g:win.undo");
}

#[test]
fn true_duplicates_go_by_action_or_by_keystroke_and_label() {
    let f = frame(vec![
        menu("File", vec![gm("Quit", "app.quit"), keys("Copy", "<Primary>c")]),
        menu("Edit", vec![gm("Leave", "app.quit"), dm("_Copy", 9).with_accel("Ctrl+C"), dm("Copy", 8)]),
    ]);
    let all = everywhere(&f);
    assert_eq!(all.iter().filter(|(_, l)| l == "Leave").count(), 0, "{all:?}");
    // The curated Copy wins (keystroke and label); the dbusmenu one with
    // the same keystroke and label goes; the one with no keystroke stays.
    assert_eq!(all.iter().filter(|(_, l)| l.contains("Copy")).count(), 2, "{all:?}");
    assert_eq!(labels(&f, "edit")[4], "Copy");
    assert_eq!(render_ids(&f, "edit").last().unwrap(), "d:8");
}

#[test]
fn same_command_needs_the_action_or_both_keystroke_and_label() {
    assert!(same_command(&gm("Quit", "app.quit"), &gm("Leave", "app.quit")));
    assert!(same_command(&keys("Copy", "<Primary>c"), &dm("_Copy", 1).with_accel("Ctrl+C")));
    assert!(!same_command(&keys("Copy", "<Primary>c"), &dm("Copy", 1)));
    assert!(!same_command(&keys("Copy", "<Primary>c"), &keys("Copy Link", "<Primary>c")));
    assert!(!same_command(&gm("Close Tab", "win.close-tab"), &gm("Close Window", "win.close-window")));
    assert!(!same_command(&dm("Copy", 1), &dm("Copy", 2)));
}

#[test]
fn match_strengths() {
    assert_eq!(dedupe_match(&gm("Whatever", "app.quit")), Some(("quit", Strength::Action)));
    assert_eq!(dedupe_match(&keys("Undo", "<Primary>z")), Some(("undo", Strength::Twin)));
    assert_eq!(dedupe_match(&dm("Paste", 1)), Some(("paste", Strength::Label)));
    assert_eq!(dedupe_match(&keys("Undo Typing", "<Primary>z")), Some(("undo", Strength::Keys)));
    // Keystroke and label disagree: the label decides.
    assert_eq!(dedupe_match(&keys("Redo", "<Primary>z")), Some(("redo", Strength::Label)));
    assert_eq!(dedupe_match(&dm("Frob", 1)), None);
    assert!(Strength::Action < Strength::Twin && Strength::Twin < Strength::Label && Strength::Label < Strength::Keys);
}

#[test]
fn a_label_match_with_the_baselines_keystroke_or_none_keeps_the_fallback() {
    let f = frame(vec![menu("Edit", vec![dm("Paste", 2), dm("Copy", 3).with_accel("Ctrl+Shift+C")])]);
    assert_eq!(find(&f, "edit", "Paste").sources, vec![Source::Dbusmenu { id: 2 }, Source::Keys { accel: "<Primary>v".into() }]);
    assert_eq!(find(&f, "edit", "Paste").accel, "", "a fallback is not the app's accelerator (R2-1)");
    // Its own different keystroke: no fallback to the baseline's.
    assert_eq!(find(&f, "edit", "Copy").sources, vec![Source::Dbusmenu { id: 3 }]);
}
