//! B1-11 at fixture level for an app with no accelerator table: the
//! frame JSON snake sends for a Text Editor-modelled harvest.

use super::b1_11::{app_menu, draft, labelled, shape, tables, wire};
use crate::config::accels::find;
use crate::layout::tests::fixtures::TEXT_EDITOR_FRAME;
use crate::resolve::harvested::Harvested;

fn text_editor() -> Harvested {
    let dir = format!(
        "{}/tests/fixtures/harvest/texteditor",
        env!("CARGO_MANIFEST_DIR")
    );
    let ui = |name: &str| std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
    let docs = [
        (
            "/org/gnome/TextEditor/ui/editor-window.ui",
            ui("editor-window.ui"),
        ),
        (
            "/org/gnome/TextEditor/shortcuts-dialog.ui",
            ui("shortcuts-dialog.ui"),
        ),
    ];
    let d = draft(&docs, "1234");
    let found = find(
        "org.gnome.TextEditor",
        d.identity.build_id.as_deref(),
        &tables(),
    );
    assert_eq!(found.table, None);
    Harvested::with_keys(&d, Some("org.gnome.TextEditor"), None)
}

#[test]
fn text_editor_with_no_table_shows_what_its_files_state() {
    let h = text_editor();
    assert_eq!(
        shape(&wire(&h, "Text Editor", TEXT_EDITOR_FRAME, "app")),
        app_menu(&["About Text Editor", "Preferences [<Primary>comma]"])
    );
    // File: Close Tab carries the app's key (its tab menu's attribute,
    // which its dialog's "Close document" agrees with); Close Window is
    // GtkWindow's own close with no key, never the tab's Ctrl+W (L1-2).
    let file = wire(&h, "Text Editor", TEXT_EDITOR_FRAME, "file");
    assert_eq!(labelled(&file, "Close Tab")["accel"], "<Primary>w");
    let close = file.last().unwrap();
    assert_eq!(
        (
            close["label"].as_str(),
            close["id"].as_str(),
            close.get("accel")
        ),
        (Some("Close Window"), Some("a:window.close"), None)
    );
    assert_eq!(labelled(&file, "New Window")["accel"], "<Primary>n");
    assert_eq!(labelled(&file, "Save")["accel"], "<Primary>s");
}
