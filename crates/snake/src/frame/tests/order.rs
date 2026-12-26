//! Frame order, baselines, the AppName/Window split, and the wire shape of
//! the top level.

use super::*;
use crate::defaults::build_default_menus;
use crate::menu::wire::{from_wire, Origin};

const BARE: [&str; 6] = ["app", "file", "edit", "view", "window", "help"];

#[test]
fn an_app_with_no_menus_gets_the_whole_frame_with_baselines() {
    let f = frame(vec![]);
    assert_eq!(f.keys(), BARE);
    assert_eq!(labels(&f, "app"), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!(labels(&f, "file"), ["Close Window"]);
    assert_eq!(labels(&f, "edit"), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All"]);
    assert_eq!(labels(&f, "view"), ["[fullscreen]"]);
    assert_eq!(labels(&f, "window"), ["[window-management]"]);
    assert_eq!(labels(&f, "help"), ["Help"], "Keyboard Shortcuts: no frame item (R2-2)");
    for m in &f.menus {
        assert!(!m.items.is_empty(), "{} is empty", m.key);
    }
}

#[test]
fn baseline_items_are_keystrokes() {
    let f = frame(vec![]);
    let accel = |key: &str, label: &str| find(&f, key, label).keystroke().unwrap().to_string();
    assert_eq!(accel("file", "Close Window"), "<Primary>w");
    assert_eq!(accel("edit", "Undo"), "<Primary>z");
    assert_eq!(accel("edit", "Redo"), "<Primary><Shift>z");
    assert_eq!(accel("edit", "Cut"), "<Primary>x");
    assert_eq!(accel("edit", "Copy"), "<Primary>c");
    assert_eq!(accel("edit", "Paste"), "<Primary>v");
    assert_eq!(accel("edit", "Select All"), "<Primary>a");
    // No Keyboard Shortcuts keystroke item, in any case (R2-2).
    assert!(!labels(&f, "help").contains(&"Keyboard Shortcuts".to_string()));
    assert_eq!(accel("help", "Help"), "F1");
    let app = f.menu("k:app").unwrap();
    assert_eq!(app.label, "Foo");
    assert_eq!(app.items[0].label, "Hide Foo");
}

#[test]
fn app_menus_sit_between_view_and_window_in_the_apps_order() {
    let f = frame(vec![
        menu("_Bookmarks", vec![gm("Add Bookmark", "win.bookmark-add")]),
        menu("_File", vec![gm("Save", "app.save")]),
        menu("Tools", vec![gm("Frobnicate", "app.frobnicate")]),
    ]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "other:1", "window", "help"]);
    assert_eq!(f.menu("k:other:0").unwrap().label, "Bookmarks");
    assert_eq!(f.menu("k:other:1").unwrap().label, "Tools");
    assert_eq!(labels(&f, "other:0"), ["Add Bookmark"]);
}

#[test]
fn window_management_is_under_window_and_not_in_appname() {
    let f = frame(vec![menu("Window", vec![gm("Next Tab", "win.next-tab")])]);
    assert_eq!(labels(&f, "window"), ["[window-management]", "—", "Next Tab"]);
    let found: Vec<_> = everywhere(&f).into_iter().filter(|(_, l)| l == "[window-management]").collect();
    assert_eq!(found, [("window".to_string(), "[window-management]".to_string())]);
    assert!(!labels(&f, "app").iter().any(|l| l.contains("window")));
}

#[test]
fn top_level_is_lazily_served_k_submenus_in_frame_order() {
    let f = frame(vec![menu("Tools", vec![gm("Frob", "app.frob")])]);
    let top = f.top_level();
    let ids: Vec<_> = top.iter().map(|m| m.submenu_id.as_str()).collect();
    assert_eq!(ids, ["k:app", "k:file", "k:edit", "k:view", "k:other:0", "k:window", "k:help"]);
    for m in &top {
        assert_eq!(m.item_type, "submenu");
        assert_eq!(m.id, m.submenu_id);
        assert!(m.children.is_empty() && m.enabled);
    }
    let labels: Vec<_> = top.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(labels, ["Foo", "File", "Edit", "View", "Tools", "Window", "Help"]);
}

#[test]
fn render_gives_ids_for_each_source_and_none_for_unknown_menus() {
    let mut f = frame(vec![
        menu("File", vec![gm("Save", "app.save"), dm("Export", 4)]),
        menu("Extras", vec![keys("Thing", "<Primary>t")]),
    ]);
    assert_eq!(render_ids(&f, "file"), ["g:app.save", "d:4", "", ""]);
    assert_eq!(render_ids(&f, "other:0"), [""]);
    assert!(f.render("k:nope", &Exported).is_none());
    assert!(f.render("g:3", &Exported).is_none());
    f.menus.clear();
    assert!(f.render("k:app", &Exported).is_none());
}

#[test]
fn top_level_items_that_are_not_menus_add_no_menu_and_land_in_appname() {
    let f = frame(vec![gm("Loose", "app.loose"), sep()]);
    assert_eq!(f.keys(), BARE);
    assert_eq!(everywhere(&f).iter().filter(|(_, l)| l == "Loose").collect::<Vec<_>>(), [&("app".to_string(), "Loose".to_string())]);
}

#[test]
fn an_app_menu_emptied_by_dedupe_is_dropped() {
    let f = frame(vec![menu("Application", vec![gm("About Foo", "app.about"), sep(), gm("Quit", "app.quit")])]);
    assert_eq!(f.keys(), BARE);
    assert_eq!(labels(&f, "app"), ["About Foo", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
}

#[test]
fn the_default_menus_fill_the_frame_without_doubling_its_baselines() {
    let menus = build_default_menus().iter().map(|m| from_wire(m, Origin::Curated)).collect();
    let f = frame(menus);
    assert_eq!(f.keys(), BARE);
    assert_eq!(labels(&f, "file"), ["New", "Open", "—", "Save", "Save As", "—", "Close"]);
    assert_eq!(labels(&f, "edit"), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Find"]);
    assert_eq!(labels(&f, "view"), ["Zoom In", "Zoom Out", "Reset Zoom", "—", "Fullscreen"]);
    assert_eq!(find(&f, "view", "Fullscreen").keystroke(), Some("F11"));
}
