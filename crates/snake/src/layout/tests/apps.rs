//! Placement for the spike apps' real action lists and shortcuts.

use super::*;

#[test]
fn text_editor_frame_and_text_view() {
    let te = text_editor();
    assert_eq!(
        layout(&te),
        [
            (
                "File".to_string(),
                strs(&[
                    "New Document", "New Window", "Open…", "Save", "Save As…", "Print…", "Close Tab",
                    "Close Window",
                ])
            ),
            (
                "Edit".to_string(),
                strs(&[
                    "Undo", "Redo", "Cut", "Copy", "Paste", "Select All", "Find…", "Find and Replace…",
                    "Emoji & Symbols", "Preferences",
                ])
            ),
            ("View".to_string(), strs(&["Zoom In", "Zoom Out", "Actual Size", "Fullscreen"])),
            (
                "Window".to_string(),
                strs(&["Next Tab", "Previous Tab", "Move Tab Left", "Move Tab Right", "Move Tab to New Window"])
            ),
            // Its shortcuts title alone places no Keyboard Shortcuts (R2-2).
            ("Help".to_string(), strs(&["Help"])),
        ]
    );
}

#[test]
fn text_editor_sources_and_accelerators() {
    let te = text_editor();
    let check = |label: &str, sources: Vec<Source>, accel: &str| {
        let it = item(&te, label);
        assert_eq!(it.sources, sources, "{label}");
        assert_eq!(it.accel, accel, "{label}");
    };
    // Shortcut titles give Text Editor's own keys.
    check("New Document", vec![atspi("session.new-draft"), keys("<Primary>t")], "<Primary>t");
    check("Open…", vec![atspi("win.open"), keys("<Primary>o")], "<Primary>o");
    check("Save As…", vec![atspi("page.save-as"), keys("<Primary><Shift>s")], "<Primary><Shift>s");
    check("Find and Replace…", vec![atspi("page.begin-replace"), keys("<Primary>h")], "<Primary>h");
    check("Preferences", vec![atspi("win.show-preferences"), keys("<Primary>comma")], "<Primary>comma");
    check(
        "Move Tab Left",
        vec![atspi("page.move-left"), keys("<Primary><Shift>Page_Up")],
        "<Primary><Shift>Page_Up",
    );
    // No title for Print: the table's standard key, a fallback source
    // only; a guess is not shown on an item its action runs (R2-1).
    check("Print…", vec![atspi("page.print"), keys("<Primary>p")], "");
    // No title and no standard key: the action alone.
    check("Close Window", vec![atspi("window.close")], "");
    // The toggle wins over the plain fullscreen action.
    check("Fullscreen", vec![atspi("win.toggle-fullscreen"), keys("F11")], "");
    // Edit actions come from the text widget; cut and copy keep the
    // keystroke first, the rest follow plan order.
    check("Undo", vec![atspi("text.undo"), keys("<Primary>z")], "<Primary>z");
    check("Cut", vec![keys("<Primary>x"), atspi("clipboard.cut")], "<Primary>x");
    check("Copy", vec![keys("<Primary>c"), atspi("clipboard.copy")], "<Primary>c");
    check("Paste", vec![atspi("clipboard.paste"), keys("<Primary>v")], "<Primary>v");
    check("Select All", vec![atspi("selection.select-all"), keys("<Primary>a")], "<Primary>a");
    check("Emoji & Symbols", vec![atspi("misc.insert-emoji"), keys("<Primary>period")], "<Primary>period");
    // Keystroke-only, from shortcut titles with no listed action.
    check("New Window", vec![keys("<Primary>n")], "<Primary>n");
    check("Next Tab", vec![keys("<Primary>Page_Down")], "<Primary>Page_Down");
    check("Actual Size", vec![keys("<Primary>0")], "<Primary>0");
    check("Help", vec![keys("F1")], "F1");
    // Close document is <Primary>w, the Close Window key. window.close
    // holds Close Window's place, so the frame will not file Close Tab
    // there by that key, and it keeps it (L1-2).
    check("Close Tab", vec![atspi("win.close-current-page"), keys("<Primary>w")], "<Primary>w");
    assert_eq!(item(&te, "Undo").provenance, "layout:atspi@text-view");
    assert_eq!(item(&te, "Save").provenance, "layout:atspi@frame");
    assert_eq!(item(&te, "Help").provenance, "layout:keys");
}

#[test]
fn text_editor_leaves_out_settings_tabs_and_discards() {
    let actions = placed_actions(&text_editor());
    for name in [
        "settings.show-line-numbers", "settings.wrap-text", "settings.spellcheck", "win.close-other-pages",
        "page.infobar-discard-changes", "page.confirm-save", "page.copy-all", "page.change-encoding",
        "win.show-primary-menu", "default.activate", "window.minimize", "window.toggle-maximized",
        "selection.delete", "buffer.delete-line", "win.fullscreen", "win.close-page-or-window",
    ] {
        assert!(!actions.iter().any(|a| a == name), "{name} placed");
    }
}

#[test]
fn text_editor_frame_alone_keeps_edit_keystrokes() {
    // Before A1 reads the focused text widget: Edit items come from the
    // shortcut titles as keystrokes.
    let te = input(listed(fixtures::TEXT_EDITOR_FRAME), accel_shortcuts(fixtures::TEXT_EDITOR_SHORTCUTS), vec![]);
    assert_eq!(item(&te, "Undo").sources, vec![keys("<Primary>z")]);
    assert_eq!(item(&te, "Copy").sources, vec![keys("<Primary>c")]);
    assert_eq!(item(&te, "Emoji & Symbols").sources, vec![keys("<Primary>period")]);
    assert_eq!(item(&te, "Save").provenance, "layout:atspi");
}

#[test]
fn loupe_takes_window_actions_from_its_child_node() {
    let lp = loupe(false);
    assert_eq!(
        layout(&lp),
        [
            ("File".to_string(), strs(&["Open…", "Save As…", "Close Window"])),
            // No Fullscreen: Loupe lists no fullscreen action, and F11 from
            // its shortcut title would only replace the builtin (L1-3).
            ("View".to_string(), strs(&["Zoom In", "Zoom Out", "Actual Size"])),
            ("Help".to_string(), strs(&["About"])),
        ]
    );
    let open = item(&lp, "Open…");
    assert_eq!(open.sources, vec![atspi("win.open"), keys("<Primary>o")]);
    assert_eq!(open.provenance, "layout:atspi@LpImageWindow");
    assert_eq!(item(&lp, "About").sources, vec![atspi("win.about")]);
    // Original Scale is Loupe's actual size, on <Ctrl>1; the first of
    // "<Ctrl>plus plus" is used.
    assert_eq!(item(&lp, "Actual Size").sources, vec![keys("<Primary>1")]);
    assert_eq!(item(&lp, "Zoom In").accel, "<Primary>plus");
    assert_eq!(item(&lp, "Close Window").sources, vec![atspi("window.close")]);
}

#[test]
fn loupe_with_an_image_gets_print_but_never_trash_or_delete() {
    let lp = loupe(true);
    assert_eq!(item(&lp, "Print…").sources, vec![atspi("win.print"), keys("<Primary>p")]);
    let actions = placed_actions(&lp);
    for name in ["win.trash", "win.delete", "win.set-background", "win.copy-image", "win.next", "win.first"] {
        assert!(!actions.iter().any(|a| a == name), "{name} placed");
    }
    // win.copy-image is Loupe's, not the clipboard's: Copy is not placed
    // from it (Loupe's title for <Ctrl>C names no table command either).
    assert!(layout(&lp).iter().all(|(m, _)| m != "Edit"));
}

#[test]
fn papers_frame_without_a_document() {
    let pp = papers(false);
    assert_eq!(
        layout(&pp),
        [
            ("File".to_string(), strs(&["Open…", "Print…", "Close Window"])),
            ("Edit".to_string(), strs(&["Copy", "Select All", "Find…"])),
            ("View".to_string(), strs(&["Zoom In", "Zoom Out", "Actual Size", "Fullscreen"])),
        ]
    );
    assert_eq!(item(&pp, "Fullscreen").sources, vec![atspi("win.fullscreen"), keys("F11")]);
    // GtkWindow's window.close is preferred to the app's win.close.
    assert_eq!(item(&pp, "Close Window").sources, vec![atspi("window.close")]);
    assert_eq!(item(&pp, "Print…").sources, vec![keys("<Primary>p")]);
    assert_eq!(item(&pp, "Find…").sources, vec![keys("<Primary>f")]);
    assert_eq!(item(&pp, "Actual Size").sources, vec![keys("<Primary>0")]);
    let actions = placed_actions(&pp);
    for name in ["win.presentation", "win.night-mode", "win.escape"] {
        assert!(!actions.iter().any(|a| a == name), "{name} placed");
    }
}

#[test]
fn papers_with_a_document_prints_and_saves_through_doc_actions() {
    let pp = papers(true);
    assert_eq!(item(&pp, "Print…").sources, vec![atspi("doc.print"), keys("<Primary>p")]);
    assert_eq!(item(&pp, "Save As…").sources, vec![atspi("doc.save-as"), keys("<Primary><Shift>s")]);
    for name in ["doc.open-copy", "doc.continuous", "doc.rotate-right", "doc.show-properties"] {
        assert!(!placed_actions(&pp).iter().any(|a| a == name), "{name} placed");
    }
}

#[test]
fn papers_bound_actions_count_without_the_atspi_list() {
    // Before A1 has listed anything: Papers' shortcuts bind win.open,
    // win.close and win.fullscreen, which are placed (enabled state comes
    // from AT-SPI when the menu opens); app.help and app.shortcuts are
    // left to the name table (S1).
    let pp = input(vec![], mixed_shortcuts(fixtures::PAPERS_SHORTCUTS), vec![]);
    let open = item(&pp, "Open…");
    assert_eq!(open.sources, vec![atspi("win.open"), keys("<Primary>o")]);
    assert_eq!(open.provenance, "layout:shortcut");
    assert_eq!(item(&pp, "Close Window").sources, vec![atspi("win.close")]);
    let actions = placed_actions(&pp);
    for name in ["app.help", "app.shortcuts", "app.new", "win.presentation", "win.night-mode", "doc.digital-signing"] {
        assert!(!actions.iter().any(|a| a == name), "{name} placed");
    }
}

#[test]
fn files_selection_actions_are_never_placed() {
    let files = input(listed(fixtures::FILES_SELECTION), vec![], vec![]);
    assert!(place(&files).is_empty(), "{:?}", layout(&files));
}
