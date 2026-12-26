//! B1-6: Files (Nautilus) through step 4, from fixtures modelled on its
//! real `.ui` files (`tests/fixtures/harvest/nautilus/`) and the AT-SPI
//! action list its window gives headless with no selection (59 to 61 live
//! on devpc; these 55 were read by the harness). Its primary menu's
//! commands land in File, Edit and the AppName and Help menus, its view
//! options in View; its tab and file context menus never show.

use super::*;
use crate::frame::Convention;
use crate::resolve::harvested::Harvested;
use crate::resolve::{harvest_applies, layout_menus};

/// Files' window, headless, no selection (the harness, 2026-12-08).
pub(super) const LIVE: &[&str] = &[
    "default.activate",
    "pathbar.open-item-new-tab",
    "pathbar.open-item-new-window",
    "pathbar.properties",
    "row.eject",
    "row.empty-trash",
    "row.format",
    "row.history-trash-settings",
    "row.mount",
    "row.properties",
    "row.remove",
    "row.rename",
    "row.rescan",
    "row.start",
    "row.stop",
    "row.unmount",
    "slot.backspaceup",
    "slot.down",
    "slot.files-view-mode-toggle",
    "slot.focus-search",
    "slot.reload",
    "slot.search-global",
    "slot.search-visible",
    "slot.up",
    "toolbar.edit-location",
    "toolbar.prompt-home-location",
    "toolbar.prompt-root-location",
    "view.copy-current-location",
    "view.create-link-shortcut",
    "view.current-directory-properties",
    "view.current-directory-xdg-terminal",
    "view.invert-selection",
    "view.new-folder",
    "view.open-current-directory-with-other-application",
    "view.open-scripts-folder",
    "view.paste_accel",
    "view.popup-menu",
    "view.properties",
    "view.select-pattern",
    "view.show-hidden-files",
    "view.visible-captions",
    "view.zoom-in",
    "view.zoom-out",
    "win.close-current-view",
    "win.close-other-tabs",
    "win.current-location-menu",
    "win.go-home",
    "win.new-tab",
    "win.restore-tab",
    "win.tab-move-left",
    "win.tab-move-new-window",
    "win.tab-move-right",
    "window.close",
    "window.minimize",
    "window.toggle-maximized",
];

pub(super) fn fixture(name: &str) -> String {
    let p = format!(
        "{}/tests/fixtures/harvest/nautilus/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

fn files() -> Harvested {
    let docs = [
        (
            "/org/gnome/nautilus/ui/nautilus-window.ui",
            fixture("window.ui"),
        ),
        (
            "/org/gnome/nautilus/ui/nautilus-toolbar.ui",
            fixture("toolbar.ui"),
        ),
        (
            "/org/gnome/nautilus/ui/nautilus-view-controls.ui",
            fixture("view-controls.ui"),
        ),
        (
            "/org/gnome/nautilus/menu/nautilus-files-view-context-menus.ui",
            fixture("context-menus.ui"),
        ),
    ];
    Harvested::from_draft(&draft_of(&docs))
}

fn frame(h: &Harvested) -> Frame {
    let live = names(LIVE);
    frame::build(&FrameInput {
        app_name: "Files".into(),
        menus: h.menus.clone(),
        layout: layout_menus(Some(h), Some(&live)),
        homepage: None,
        convention: Convention::Gtk,
    })
}

fn menu<'a>(f: &'a Frame, key: &str) -> &'a [Item] {
    &f.menus
        .iter()
        .find(|m| m.key == key)
        .unwrap_or_else(|| panic!("no {key}"))
        .items
}

fn has(items: &[Item], label: &str) -> bool {
    items
        .iter()
        .any(|i| i.label == label || has(&i.children, label))
}

#[test]
fn the_draft_marks_the_menus_its_bars_show() {
    let d = draft_of(&[
        ("/w.ui", fixture("window.ui")),
        ("/t.ui", fixture("toolbar.ui")),
        ("/v.ui", fixture("view-controls.ui")),
        ("/c.ui", fixture("context-menus.ui")),
    ]);
    let shown: Vec<(&str, bool)> = d
        .menus
        .iter()
        .map(|m| (m.id.as_str(), m.shown_in_bar))
        .collect();
    assert_eq!(
        shown,
        [
            ("app_menu", true),
            ("tab_menu_model", false),
            ("view_menu", true),
            ("background-menu", false),
            ("selection-menu", false),
        ]
    );
}

#[test]
fn the_primary_menu_merges_into_file_edit_app_and_help() {
    let h = files();
    assert!(harvest_applies(Some(&h), Some(&names(LIVE))));
    let f = frame(&h);
    let file = menu(&f, "file");
    // New Window and New Tab: File, run by the app's own actions.
    assert_eq!(labels(&file[..2]), ["New Window", "New Tab"]);
    assert_eq!(file[0].sources, [gtk("app.clone-window")]);
    assert_eq!(file[1].sources, [gtk("win.new-tab"), atspi("win.new-tab")]);
    // Undo and Redo: the app's items in the frame's Edit slots.
    let edit = menu(&f, "edit");
    assert_eq!(labels(&edit[..2]), ["Undo", "Redo"]);
    assert_eq!(edit[0].sources[0], gtk("win.undo"));
    assert_eq!(edit[1].sources[0], gtk("win.redo"));
    // About and Preferences in AppName; Keyboard Shortcuts and Help in Help.
    let app = menu(&f, "app");
    assert_eq!(labels(&app[..2]), ["About Files", "Preferences"]);
    let help = menu(&f, "help");
    assert_eq!(labels(help), ["Keyboard Shortcuts", "Help"]);
    // Before B1-6 the whole primary menu took one role (Help won an
    // Edit/Help tie), so New Window and New Tab sat in Help.
    assert!(!has(help, "New Window") && !has(help, "New Tab"));
    // Every command once.
    for label in [
        "New Window",
        "New Tab",
        "Undo",
        "Redo",
        "About Files",
        "Preferences",
        "Keyboard Shortcuts",
        "Help",
    ] {
        let n = f
            .menus
            .iter()
            .map(|m| all(&m.items).iter().filter(|i| i.label == label).count())
            .sum::<usize>();
        assert_eq!(n, 1, "{label}");
    }
}

#[test]
fn the_view_options_menu_lands_in_view() {
    let f = frame(&files());
    let view = menu(&f, "view");
    assert_eq!(labels(&view[..2]), ["Show Hidden Files", "—"]);
    let hidden = &view[0];
    assert_eq!(hidden.accel, "<Primary>h");
    assert_eq!(
        hidden.sources,
        [atspi("view.show-hidden-files"), keys("<Primary>h")]
    );
    // Its single-item section has no role of its own; the menu's only
    // role (View) places it.
    assert!(has(view, "Visible Columns…"));
    assert!(!has(menu(&f, "app"), "Visible Columns…"));
    // The widget slots (zoom buttons) and the empty Sort section add nothing.
    assert!(!has(view, "zoom-in") && !has(view, "Sort"));
}

/// Every item of `items`, at any depth.
fn all(items: &[Item]) -> Vec<&Item> {
    items
        .iter()
        .flat_map(|i| std::iter::once(i).chain(all(&i.children)))
        .collect()
}

#[test]
fn context_menus_never_reach_the_bar() {
    let f = frame(&files());
    let every: Vec<&Item> = f.menus.iter().flat_map(|m| all(&m.items)).collect();
    // The tab menu (AdwTabView's right click) and the file view's
    // selection and background menus (built in code): none of their own
    // items, and none of their destructive or selection-bound actions.
    for label in [
        "Restore Closed Tab",
        "Close Other Tabs",
        "Close Tab",
        "Move to Trash",
        "Delete Permanently…",
        "Rename…",
        "New Folder…",
    ] {
        assert!(!every.iter().any(|i| i.label == label), "{label}");
    }
    for action in [
        "win.close-other-tabs",
        "win.restore-tab",
        "view.move-to-trash",
        "view.delete-permanently-shortcut",
        "view.rename",
        "view.new-folder",
    ] {
        assert!(
            !every.iter().any(|i| i.action_name() == Some(action)),
            "{action}"
        );
    }
    // Their actions still count as the app's own (L1-4).
    assert!(files().known.iter().any(|a| a == "view.move-to-trash"));
}

#[test]
fn an_absent_primary_menu_action_is_shown_not_dropped() {
    // Nothing to undo: win.undo is not in the live list. The item stays,
    // run by its action (exported first, then AT-SPI), and AT-SPI says
    // disabled rather than falling back to the keystroke (L1-4).
    let f = frame(&files());
    let undo = menu(&f, "edit")[0].clone();
    assert!(!LIVE.contains(&"win.undo"));
    let live = crate::resolve::avail::Sources {
        atspi: Some(names(LIVE)),
        ..Default::default()
    };
    let wire = crate::menu::wire::to_wire(&undo, &live);
    assert_eq!((wire.label.as_str(), wire.enabled), ("Undo", false));
}
