//! B1-11 at fixture level: the frame JSON snake sends for a
//! Nautilus-modelled harvest with an accelerator table entry for its
//! build-id, and with a stale one (`b1_11_editor` has an app with no
//! table). The extension and cabbie turn these accelerators into ⌘, ⌘W
//! and so on; the builtins' keys are theirs.

use serde_json::Value;

use super::nautilus::{fixture as nautilus_ui, LIVE};
use super::*;
use crate::actions::avail::Live;
use crate::actions::ActionTable;
use crate::config::accels::{find, AccelDirs};
use crate::frame::Convention;
use crate::gmenu::ActionDesc;
use crate::harvest::model::{BinaryIdentity, Provenance, ResourceOrigin};
use crate::harvest::scan::{ScanResult, UiDoc};
use crate::resolve::avail::Sources;
use crate::resolve::harvested::Harvested;
use crate::resolve::layout_menus;

/// The fixture table's build-id (`tests/fixtures/accels/`).
const BUILD: &str = "0a27a4a6000000000000000000000000000000b7";
/// The parameterless actions the fixture apps export.
const EXPORTED: &[&str] = &[
    "app.about",
    "app.preferences",
    "app.help",
    "app.shortcuts",
    "app.clone-window",
    "win.new-tab",
    "win.close-current-view",
    "app.new-window",
    "win.close-current-page",
];
const ADW: &[&str] = &["libadwaita-1.so.0", "libgtk-4.so.1"];

pub(super) fn draft(docs: &[(&str, String)], build_id: &str) -> AppDraft {
    let identity = BinaryIdentity {
        path: "/usr/bin/app".into(),
        mtime_secs: 0,
        mtime_nanos: 0,
        size: 1,
        build_id: Some(build_id.into()),
    };
    let mut scan = ScanResult::default();
    scan.needed = ADW.iter().map(|s| s.to_string()).collect();
    scan.docs = docs
        .iter()
        .map(|(resource, text)| UiDoc {
            provenance: Provenance {
                file: "/usr/bin/app".into(),
                origin: ResourceOrigin::ElfSection {
                    section: ".gresource.app".into(),
                    resource: resource.to_string(),
                },
            },
            text: text.clone(),
        })
        .collect();
    build_draft(identity, scan)
}

/// The table directory of the fixtures, as the shipped one.
pub(super) fn tables() -> AccelDirs {
    AccelDirs {
        user: None,
        shipped: Some(format!("{}/tests/fixtures/accels", env!("CARGO_MANIFEST_DIR")).into()),
    }
}

/// Files' documents: (resource, fixture file).
const FILES_DOCS: [(&str, &str); 5] = [
    ("/org/gnome/nautilus/ui/nautilus-window.ui", "window.ui"),
    ("/org/gnome/nautilus/ui/nautilus-toolbar.ui", "toolbar.ui"),
    (
        "/org/gnome/nautilus/ui/nautilus-view-controls.ui",
        "view-controls.ui",
    ),
    (
        "/org/gnome/nautilus/menu/nautilus-files-view-context-menus.ui",
        "context-menus.ui",
    ),
    (
        "/org/gnome/nautilus/shortcuts-dialog.ui",
        "shortcuts-dialog.ui",
    ),
];

/// Files, its binary of `build_id`, through the table lookup.
fn files(build_id: &str) -> Harvested {
    let docs: Vec<_> = FILES_DOCS
        .iter()
        .map(|(r, f)| (*r, nautilus_ui(f)))
        .collect();
    let d = draft(&docs, build_id);
    let found = find(
        "org.gnome.Nautilus",
        d.identity.build_id.as_deref(),
        &tables(),
    );
    assert!(found.errors.is_empty(), "{:?}", found.errors);
    let table = found.table.as_ref().map(|(_, b)| b);
    Harvested::with_keys(&d, Some("org.gnome.Nautilus"), table)
}

/// Each item of a frame menu as snake sends it, in JSON.
pub(super) fn wire(h: &Harvested, name: &str, live: &[&str], key: &str) -> Vec<Value> {
    let live = names(live);
    let frame = frame::build(&FrameInput {
        app_name: name.into(),
        menus: h.menus.clone(),
        layout: layout_menus(Some(h), Some(&live)),
        homepage: None,
        convention: Convention::Gtk,
    });
    // The app exports its own actions (Files' Help is app.help, run by
    // its action, so the baseline F1 keystroke is not what runs it).
    let table = ActionTable(
        EXPORTED
            .iter()
            .map(|n| {
                (
                    n.to_string(),
                    ActionDesc {
                        enabled: true,
                        param: String::new(),
                        state: None,
                    },
                )
            })
            .collect(),
    );
    let avail = Sources {
        atspi: Some(live),
        live: Live { table },
        ..Default::default()
    };
    let items = frame
        .render(&format!("k:{key}"), &avail)
        .unwrap_or_else(|| panic!("no {key}"));
    items
        .iter()
        .map(|i| serde_json::to_value(i).unwrap())
        .collect()
}

/// "[builtin]", "—", or "Label" with " [accel]" when it has one.
pub(super) fn shape(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .map(|i| match i["type"].as_str().unwrap() {
            "builtin" => format!("[{}]", i["builtin"].as_str().unwrap()),
            "separator" => "—".into(),
            _ => match i["accel"].as_str() {
                Some(a) => format!("{} [{a}]", i["label"].as_str().unwrap()),
                None => i["label"].as_str().unwrap().into(),
            },
        })
        .collect()
}

pub(super) fn labelled<'a>(items: &'a [Value], label: &str) -> &'a Value {
    items
        .iter()
        .find(|i| i["label"] == label)
        .unwrap_or_else(|| panic!("no {label} in {:?}", shape(items)))
}

const TAIL: [&str; 7] = [
    "—",
    "[hide-app]",
    "[hide-others]",
    "[show-all]",
    "[app-extension]",
    "—",
    "[quit-app]",
];

pub(super) fn app_menu(head: &[&str]) -> Vec<String> {
    head.iter().chain(&TAIL).map(|s| s.to_string()).collect()
}

#[test]
fn files_with_a_table_entry_for_its_build_shows_its_keys() {
    let h = files(BUILD);
    assert_eq!(
        shape(&wire(&h, "Files", LIVE, "app")),
        app_menu(&["About Files", "Preferences [<Primary>comma]"])
    );
    // File: its own close, titled "Close Window or Tab" in its dialog,
    // in the Close Window slot with the table's key, run by its action.
    // (L1's keystroke-only Open… is the dialog's "Open", whose first key
    // is Return; no table entry concerns it.)
    let file = wire(&h, "Files", LIVE, "file");
    assert_eq!(
        shape(&file),
        [
            "New Window [<Primary>n]",
            "New Tab [<Primary>t]",
            "—",
            "Open… [Return]",
            "—",
            "Close Window [<Primary>w]"
        ]
    );
    let close = labelled(&file, "Close Window");
    assert_eq!(
        (close["id"].as_str().unwrap(), close["enabled"].as_bool()),
        ("a:win.close-current-view", Some(true))
    );
    // Edit: Undo and Redo with the table's keys, disabled (nothing to undo).
    let edit = wire(&h, "Files", LIVE, "edit");
    assert_eq!(
        shape(&edit[..2]),
        ["Undo [<Primary>z]", "Redo [<Primary><Shift>z]"]
    );
    assert_eq!(edit[0]["enabled"], false);
    let help = wire(&h, "Files", LIVE, "help");
    assert_eq!(
        shape(&help),
        ["Keyboard Shortcuts [<Primary>question]", "Help [F1]"]
    );
}

#[test]
fn files_with_a_stale_build_id_loses_every_table_key() {
    let h = files("0a27a4a6000000000000000000000000000000b8");
    assert_eq!(
        shape(&wire(&h, "Files", LIVE, "app")),
        app_menu(&["About Files", "Preferences"])
    );
    let file = wire(&h, "Files", LIVE, "file");
    assert_eq!(
        shape(&file),
        [
            "New Window",
            "New Tab",
            "—",
            "Open… [Return]",
            "—",
            "Close Window"
        ]
    );
    // Still its own close in the slot, with no key (its key is runtime).
    assert_eq!(
        labelled(&file, "Close Window")["id"],
        "a:win.close-current-view"
    );
    assert_eq!(
        shape(&wire(&h, "Files", LIVE, "edit")[..2]),
        ["Undo", "Redo"]
    );
    // What the files state stays: the toolkit's Ctrl+? and the view
    // menu's own attribute.
    assert_eq!(
        shape(&wire(&h, "Files", LIVE, "help")),
        ["Keyboard Shortcuts [<Primary>question]", "Help"]
    );
    assert_eq!(
        shape(&wire(&h, "Files", LIVE, "view")[..1]),
        ["Show Hidden Files [<Primary>h]"]
    );
}
