//! R2-2 with a real snake and a fake AT-SPI app on private buses
//! (`a11y_fake`): at step 5 (no curated, exported or harvested menu, no
//! exported actions), AT-SPI finding the window's application is what
//! makes snake treat the app as a GTK-convention app, with the frame's
//! keystroke baselines and the default menus. With the accessibility bus
//! off nothing is known, and snake guesses no keystroke.

mod a11y_fake;
mod bus_support;

use a11y_fake::*;
use serde_json::Value as Json;

fn labels(items: &[Json]) -> Vec<String> {
    items
        .iter()
        .map(|i| match i["type"].as_str() {
            Some("separator") => "—".to_string(),
            Some("builtin") => format!("[{}]", i["builtin"].as_str().unwrap_or("")),
            _ => i["label"].as_str().unwrap_or("").to_string(),
        })
        .collect()
}

#[test]
fn an_app_atspi_maps_is_known_and_one_it_cannot_is_not() {
    let mut w = World::start("cva", &["Doc"], &[]);
    let changed = w.menus_changed();
    // The window is mapped and lists no action at all: still found. The
    // first frame does not wait for AT-SPI (R4-1), so the convention is
    // not known in it; the read that maps the app updates it, and the
    // extension's refetch gets the GTK convention.
    w.focus_and_refetch(
        &changed,
        "org.example.Mapped",
        1,
        std::time::Duration::from_secs(1),
    );
    let log = w.log();
    let (unknown, gtk) = (
        log.find("keystroke convention: Unknown"),
        log.find("keystroke convention: Gtk"),
    );
    assert!(unknown.is_some() && gtk.is_some() && unknown < gtk, "{log}");
    let edit = w.open("k:edit");
    assert_eq!(
        labels(&edit),
        [
            "Undo",
            "Redo",
            "—",
            "Cut",
            "Copy",
            "Paste",
            "Select All",
            "—",
            "Find"
        ]
    );
    // The default File menu's Close (Ctrl+W) takes Close Window's place.
    let file = w.open("k:file");
    assert_eq!(
        labels(&file),
        ["New", "Open", "—", "Save", "Save As", "—", "Close"]
    );
    let close = file.last().unwrap();
    assert_eq!(
        (close["id"].as_str(), close["accel"].as_str()),
        (Some(""), Some("<Primary>w"))
    );
    assert_eq!(labels(&w.open("k:help")), ["Help"]);

    // The accessibility bus stops: the next focus cannot use AT-SPI, and
    // nothing else says what the app is.
    w.a11y_off();
    w.focus("org.example.Unmapped", 1);
    assert!(
        w.log().contains("keystroke convention: Unknown"),
        "{}",
        w.log()
    );
    assert_eq!(labels(&w.open("k:edit")), ["No Items"]);
    assert_eq!(labels(&w.open("k:file")), ["[close-window]"]);
    assert_eq!(labels(&w.open("k:help")), ["No Items"]);
}
