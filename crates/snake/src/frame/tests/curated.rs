//! M1: curated files, shipped and written, run through the frame: their
//! role tags place them, and nothing is lost.

use super::no_loss::assert_nothing_lost;
use super::*;
use crate::config::curated::load;
use crate::config::tests::{configs_dir, menus as curated, LEGACY_CHROME};

#[test]
fn the_shipped_chrome_menu_fills_the_frame_by_its_roles_and_loses_nothing() {
    let menus = load(&configs_dir().join("menus/google-chrome.json")).unwrap().unwrap().menus;
    let f = build(&FrameInput { app_name: "Google Chrome".into(), menus: menus.clone(), layout: vec![], homepage: None, ..FrameInput::default() });

    assert_nothing_lost(&menus, &f);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "other:1", "other:2", "window", "help"]);
    let tops: Vec<_> = f.menus.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(tops, ["Google Chrome", "File", "Edit", "View", "History", "Bookmarks", "Tab", "Window", "Help"]);
    // K1-1's Chrome regression, on the converted file.
    assert_eq!(
        labels(&f, "file"),
        ["New Tab", "New Window", "New Incognito Window", "—", "Open File", "—", "Close Tab", "—", "Print", "—", "Close Window"]
    );
    assert_eq!(find(&f, "file", "Close Window").sources, [Source::Keys { accel: "<Primary><Shift>w".into() }]);
    assert_eq!(find(&f, "file", "Close Tab").sources, [Source::Keys { accel: "<Primary>w".into() }]);
    assert_eq!(labels(&f, "app")[0], "About Google Chrome");
    assert_eq!(labels(&f, "edit")[..7], ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All"]);
    assert_eq!(labels(&f, "view").last().unwrap(), "Fullscreen");
    // No Keyboard Shortcuts: the frame has none of its own (R2-2).
    assert_eq!(labels(&f, "help")[..3], ["Help", "—", "Help Center"]);
}

#[test]
fn the_converted_chrome_frame_equals_the_legacy_one() {
    let converted = load(&configs_dir().join("menus/google-chrome.json")).unwrap().unwrap().menus;
    let input = |menus| FrameInput { app_name: "Google Chrome".into(), menus, layout: vec![], homepage: None, ..FrameInput::default() };
    assert_eq!(build(&input(converted)), build(&input(curated(LEGACY_CHROME))));
}

#[test]
fn a_curated_v2_file_runs_through_the_frame_with_nested_submenus() {
    let menus = curated(
        r#"{"format": 2, "menus": [
            {"role": "file", "label": "Fichier", "items": [
                {"label": "Export", "items": [{"label": "PDF", "accel": "<Primary><Shift>e"}, "---", {"label": "PNG", "accel": "F4"}]}
            ]},
            {"role": "none", "label": "Go", "items": [{"label": "Back", "accel": "<Alt>Left"}]}
        ]}"#,
    );
    let f = frame(menus.clone());
    assert_nothing_lost(&menus, &f);
    assert_eq!(labels(&f, "file"), ["Export", "—", "Close Window"]);
    let export = find(&f, "file", "Export");
    assert_eq!(export.children.iter().map(show).collect::<Vec<_>>(), ["PDF", "—", "PNG"]);
    assert_eq!(f.menus[4].label, "Go");
}
