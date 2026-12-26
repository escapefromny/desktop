//! The standard app menu (menu resolution step 5): items built from the
//! app's exported action names through an allowlist, and nothing else.
//!
//! F1 apps export much more than their menus show, destructive actions
//! included (`app.kill`, `power-off`, `format-disk`), so the table names
//! each standard command's exact scoped action names. An action not named
//! here never becomes an item, whatever its name looks like.

use zbus::Connection;

use super::{ActionPaths, ActionTable};
use crate::defaults::build_default_menus;
use crate::frame::keys::{normalize_accel, shown_keystroke};
use crate::frame::Convention;
use crate::menu::wire::{from_wire, Origin};
use crate::menu::{Item, Source};

/// The source menu an entry goes in. The frame then places each item by
/// its canonical key (About, Preferences and Quit into AppName, Undo and
/// Redo into Edit's baseline, ...) or the menu by its role.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Menu {
    /// No role: its items are all claimed by AppName.
    App,
    File,
    Edit,
    View,
    Help,
}

struct Entry {
    menu: Menu,
    /// English label (labels stay English msgids in this run).
    label: &'static str,
    /// The keystroke GTK convention fixes for the command, if any: kept as
    /// the fallback source, and shown only when it runs the item (R2-1: on
    /// an action-backed item a conventional key is a guess).
    accel: &'static str,
    /// The scoped action names that mean this command, most usual first.
    /// The first one the app exports is used.
    names: &'static [&'static str],
}

const TABLE: &[Entry] = &[
    Entry { menu: Menu::App, label: "About", accel: "", names: &["app.about", "win.about", "app.show-about"] },
    Entry {
        menu: Menu::App,
        label: "Preferences",
        accel: "<Primary>comma",
        names: &[
            "app.preferences", "app.settings", "win.show-preferences", "win.preferences",
            "app.show-preferences", "app.prefs",
        ],
    },
    Entry { menu: Menu::App, label: "Quit", accel: "<Primary>q", names: &["app.quit"] },
    Entry { menu: Menu::File, label: "New Window", accel: "<Primary>n", names: &["app.new-window", "win.new-window"] },
    Entry { menu: Menu::File, label: "New Tab", accel: "<Primary>t", names: &["win.new-tab", "app.new-tab"] },
    Entry { menu: Menu::File, label: "Close Window", accel: "<Primary>w", names: &["win.close", "win.close-window"] },
    Entry { menu: Menu::Edit, label: "Undo", accel: "<Primary>z", names: &["win.undo", "app.undo"] },
    Entry { menu: Menu::Edit, label: "Redo", accel: "<Primary><Shift>z", names: &["win.redo", "app.redo"] },
    // The View baseline's "app action if found" (design: the frame).
    Entry { menu: Menu::View, label: "Fullscreen", accel: "F11", names: &["win.fullscreen", "win.toggle-fullscreen"] },
    // Run by the app's action only, never by a keystroke (R2-2).
    Entry {
        menu: Menu::Help,
        label: "Keyboard Shortcuts",
        accel: "",
        names: &["app.shortcuts", "win.show-help-overlay", "app.show-help-overlay", "win.shortcuts", "app.show-shortcuts"],
    },
    Entry { menu: Menu::Help, label: "Help", accel: "F1", names: &["app.help", "win.help", "app.show-help", "win.show-help"] },
];

/// Every action name the table allows.
#[cfg(test)]
pub(crate) fn allowed_names() -> impl Iterator<Item = &'static str> {
    TABLE.iter().flat_map(|e| e.names.iter().copied())
}

/// The standard items for the app's exported actions, as source menus for
/// the frame. Each item is run by the exported action first, then by its
/// keystroke. Actions that take a parameter are left out (a standard item
/// has no target to pass). Empty when the app exports none of the names.
pub(crate) fn standard_menus(table: &ActionTable) -> Vec<Item> {
    let mut menus: Vec<(Menu, &str, Vec<Item>)> = vec![
        (Menu::App, "", vec![]),
        (Menu::File, "File", vec![]),
        (Menu::Edit, "Edit", vec![]),
        (Menu::View, "View", vec![]),
        (Menu::Help, "Help", vec![]),
    ];
    for entry in TABLE {
        let found = entry.names.iter().find(|n| table.get(n).is_some_and(|d| d.param.is_empty()));
        let Some(name) = found else { continue };
        let mut item = Item::item(entry.label)
            .with_source(Source::GtkAction { name: (*name).into(), target: None })
            .with_provenance("name-table");
        if !entry.accel.is_empty() {
            item = item.with_source(Source::Keys { accel: entry.accel.into() });
        }
        if let Some((_, _, items)) = menus.iter_mut().find(|(m, _, _)| *m == entry.menu) {
            items.push(item);
        }
    }
    menus
        .into_iter()
        .filter(|(_, _, items)| !items.is_empty())
        .map(|(_, label, items)| Item::submenu(label, items).with_provenance("name-table"))
        .collect()
}

/// The standard menus followed by snake's default File/Edit/View menus
/// (keystrokes), as the plan's step 5 has it. A default item whose
/// keystroke a standard item already runs by is dropped, so New
/// (`Ctrl+N`) does not sit next to New Window (`Ctrl+N`).
///
/// This is a documented exception to the frame's dedupe rule (K1-1: a
/// match by keystroke alone may replace a baseline item, never drop
/// another app item). The defaults are snake's own baseline-like items,
/// not the app's, so dropping one by keystroke alone is allowed here
/// (design.md, "Decisions from review rounds", S1-4). Only default items
/// are ever dropped; the standard items all stay.
pub(crate) fn with_defaults(standard: Vec<Item>, defaults: Vec<Item>) -> Vec<Item> {
    let taken: Vec<_> = standard
        .iter()
        .flat_map(|m| &m.children)
        .filter_map(|i| shown_keystroke(i).and_then(normalize_accel))
        .collect();
    let defaults = defaults.into_iter().map(|mut menu| {
        menu.children
            .retain(|i| !i.is_leaf() || i.keystroke().and_then(normalize_accel).is_none_or(|k| !taken.contains(&k)));
        menu
    });
    standard.into_iter().chain(defaults).collect()
}

/// Menu resolution step 5, for an app with no curated and no exported
/// menu: the standard app menu from its exported action names (one
/// DescribeAll per action group, bounded), plus the default menus, and
/// whether the app is known to use the GTK keystroke convention (R2-2):
/// it exports GTK actions (DescribeAll answered with some), or AT-SPI
/// found its application (`atspi_app`). Snake's default menus are
/// keystroke guesses, so an unknown app gets none of them.
pub(crate) async fn standard_app_menu(
    conn: &Connection,
    paths: Option<&ActionPaths>,
    atspi_app: bool,
) -> (Vec<Item>, Convention) {
    let table = match paths {
        Some(paths) => ActionTable::fetch(conn, paths).await,
        None => ActionTable::default(),
    };
    step_five(&table, atspi_app)
}

/// Step 5 from what DescribeAll gave (`table`, empty when nothing
/// answered) and whether AT-SPI found the app.
pub(crate) fn step_five(table: &ActionTable, atspi_app: bool) -> (Vec<Item>, Convention) {
    let convention = match !table.0.is_empty() || atspi_app {
        true => Convention::Gtk,
        false => Convention::Unknown,
    };
    let defaults = match convention {
        Convention::Gtk => build_default_menus().iter().map(|m| from_wire(m, Origin::Curated)).collect(),
        Convention::Unknown => vec![],
    };
    (with_defaults(standard_menus(table), defaults), convention)
}
