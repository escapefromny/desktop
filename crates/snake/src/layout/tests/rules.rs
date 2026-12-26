//! The allowlist, the deny list, the app's own items, accelerators and
//! source order.

use super::*;
use crate::layout::accel::canonical;
use crate::menu::Kind;

#[test]
fn empty_inputs_place_nothing() {
    assert!(place(&LayoutInput::default()).is_empty());
    let blank = input(listed(&[""]), vec![shortcut("", "", "")], vec![]);
    assert!(place(&blank).is_empty());
}

#[test]
fn unknown_actions_stay_out() {
    let unknown = input(
        listed(&["win.frobnicate", "app.do-everything", "settings.show-line-numbers", "page.move-up", "save", "zoom"]),
        vec![],
        vec![],
    );
    assert!(place(&unknown).is_empty(), "{:?}", layout(&unknown));
}

#[test]
fn unknown_shortcut_titles_stay_out() {
    let titles = [("Frobnicate", "<Primary>k"), ("Delete the current line", "<ctrl>d")];
    let s = input(vec![], accel_shortcuts(&titles), vec![]);
    assert!(place(&s).is_empty());
}

#[test]
fn destructive_actions_are_never_placed() {
    let mut actions = listed(fixtures::DESTRUCTIVE);
    actions.extend(listed(fixtures::FILES_SELECTION));
    let shortcuts = mixed_shortcuts(&[
        ("Move Image to Trash", "Delete", ""),
        ("Permanently Delete Image", "<Shift>Delete", ""),
        ("Kill Process", "<Primary>k", "processes.kill-process"),
        ("Force Quit", "", "applications.kill-app"),
    ]);
    let d = input(actions, shortcuts, vec![]);
    assert!(place(&d).is_empty(), "{:?}", layout(&d));
}

#[test]
fn the_deny_list_wins_over_a_matching_pattern() {
    use crate::layout::table::{denied, TABLE};
    for name in fixtures::DESTRUCTIVE {
        assert!(denied(name), "{name} not denied");
        assert!(!TABLE.iter().any(|e| e.names(name)), "{name} named by the table");
    }
    assert!(denied("win.delete-everything") && denied("x.kill-all"));
    // An over-broad pattern still cannot name a denied action.
    let broad = crate::layout::table::Entry {
        role: crate::frame::roles::Role::Edit,
        label: "Delete",
        actions: &["*.delete", "*.trash", "app.kill"],
        titles: &[],
        accel: "",
        keys_first: false,
        action_only: false,
    };
    for name in ["win.delete", "view.trash", "app.kill"] {
        assert!(!broad.names(name), "{name}");
    }
    assert!(!denied("page.save") && !denied("clipboard.copy"));
}

#[test]
fn selection_editing_needs_the_clipboard_prefix() {
    // Files' view.copy and view.cut act on selected files: not the
    // clipboard actions, so Edit keeps its keystrokes.
    let f = input(listed(&["view.copy", "view.cut", "view.paste", "win.copy-image"]), vec![], vec![]);
    assert!(place(&f).is_empty(), "{:?}", layout(&f));
}

#[test]
fn the_same_action_on_two_nodes_is_placed_once_from_the_first() {
    let mut actions = on("frame", &["win.open"]);
    actions.extend(on("child", &["win.open", "page.save"]));
    let i = input(actions, vec![], vec![]);
    assert_eq!(layout(&i), [("File".to_string(), strs(&["Open…", "Save"]))]);
    assert_eq!(item(&i, "Open…").provenance, "layout:atspi@frame");
    assert_eq!(item(&i, "Save").provenance, "layout:atspi@child");
}

#[test]
fn one_item_per_command_when_several_actions_name_it() {
    let i = input(listed(&["win.fullscreen", "win.toggle-fullscreen", "win.zoom-in", "page.zoom-in"]), vec![], vec![]);
    assert_eq!(layout(&i), [("View".to_string(), strs(&["Zoom In", "Fullscreen"]))]);
    assert_eq!(item(&i, "Zoom In").sources[0], atspi("win.zoom-in"));
    assert_eq!(item(&i, "Fullscreen").sources[0], atspi("win.toggle-fullscreen"));
}

#[test]
fn app_items_are_not_duplicated_by_action_key_label_or_accel() {
    let gm = |label: &str, action: &str| Item::item(label).with_source(Source::GMenu { action: action.into(), target: None });
    let placed = vec![Item::submenu(
        "_Menu",
        vec![
            gm("_Save", "page.save"),                              // same action
            gm("Undo Typing", "win.undo"),                        // same canonical key
            gm("_Print…", "doc.print"),                           // same label
            gm("Larger Text", "win.bigger").with_accel("<Primary>plus"), // same accel
            Item::submenu("More", vec![gm("Fullscreen", "app.fs")]), // nested
        ],
    )];
    let i = input(
        listed(&["page.save", "text.undo", "page.print", "page.zoom-in", "win.fullscreen", "page.save-as"]),
        vec![],
        placed,
    );
    assert_eq!(layout(&i), [("File".to_string(), strs(&["Save As…"]))]);
}

#[test]
fn a_placed_shortcut_title_blocks_its_command() {
    let browse = Item::item("Browse to Open Document").with_source(atspi("win.browse"));
    let placed = vec![Item::submenu("Menu", vec![browse])];
    let i = input(listed(&["win.open"]), vec![], placed);
    assert!(place(&i).is_empty());
}

#[test]
fn keystroke_only_needs_a_title_with_an_accelerator() {
    // The standard key alone never places an item.
    assert!(place(&input(vec![], accel_shortcuts(&[("Save", "")]), vec![])).is_empty());
    assert!(place(&input(vec![], accel_shortcuts(&[("Save", "<Hyper>s")]), vec![])).is_empty());
    let s = input(vec![], accel_shortcuts(&[("Save", "<control>s")]), vec![]);
    assert_eq!(item(&s, "Save").sources, vec![keys("<Primary>s")]);
}

#[test]
fn an_unparseable_title_accel_falls_back_to_the_standard_one() {
    let i = input(listed(&["page.save"]), accel_shortcuts(&[("Save", "<Hyper>s")]), vec![]);
    assert_eq!(item(&i, "Save").sources, vec![atspi("page.save"), keys("<Primary>s")]);
}

#[test]
fn titles_whose_items_disagree_give_no_accelerator() {
    // "_Save…" and "Save" are one title: its items must agree (B1-7).
    let i = input(
        listed(&["page.save"]),
        accel_shortcuts(&[("_Save…", "<Alt>s"), ("Save", "<control>s")]),
        vec![],
    );
    let save = item(&i, "Save");
    assert_eq!(save.accel, "");
    assert_eq!(save.sources, vec![atspi("page.save"), keys("<Primary>s")]);
    let agree = input(listed(&["page.save"]), accel_shortcuts(&[("_Save…", "<Alt>s"), ("Save", "<alt>S")]), vec![]);
    assert_eq!(item(&agree, "Save").accel, "<Alt>s");
}

#[test]
fn an_accelerator_meaning_another_command_is_dropped() {
    // A title that binds Zoom In to <Primary>z would make the frame file it
    // as Undo; the item keeps its action only.
    let i = input(listed(&["page.zoom-in"]), accel_shortcuts(&[("Zoom In", "<Primary>z")]), vec![]);
    let zoom = item(&i, "Zoom In");
    assert_eq!(zoom.sources, vec![atspi("page.zoom-in")]);
    assert_eq!(zoom.accel, "");
    // Keystroke-only, the same item has nothing left and is not placed.
    assert!(place(&input(vec![], accel_shortcuts(&[("Zoom In", "<Primary>z")]), vec![])).is_empty());
}

#[test]
fn a_misread_accelerator_stays_when_an_action_holds_that_commands_place() {
    let titles = accel_shortcuts(&[("Close document", "<control>w")]);
    let close_tab = |i: &LayoutInput| item(i, "Close Tab");
    // Nothing holds Close Window by its action: the frame would file Close
    // Tab there by Ctrl+W, so the key is dropped.
    let alone = input(listed(&["win.close-current-page"]), titles.clone(), vec![]);
    assert_eq!(close_tab(&alone).sources, vec![atspi("win.close-current-page")]);
    // GtkWindow's window.close (L1's Close Window) holds it: Close Tab keeps it.
    let with_window = input(listed(&["win.close-current-page", "window.close"]), titles.clone(), vec![]);
    assert_eq!(close_tab(&with_window).sources, vec![atspi("win.close-current-page"), keys("<Primary>w")]);
    assert_eq!(close_tab(&with_window).accel, "<Primary>w");
    // So does the app's own menu item with a close-window action.
    let own = Item::submenu("File", vec![Item::item("Close Window").with_source(atspi("win.close-window"))]);
    let with_menu = input(listed(&["win.close-current-page"]), titles.clone(), vec![own]);
    assert_eq!(close_tab(&with_menu).accel, "<Primary>w");
    // A label-only Close Window in the app's menu holds nothing.
    let label_only = Item::submenu("File", vec![Item::keys("Close Window", "<Primary><Shift>w")]);
    let with_label = input(listed(&["win.close-current-page"]), titles, vec![label_only]);
    assert_eq!(close_tab(&with_label).accel, "");
}

#[test]
fn output_is_role_menus_of_leaf_items() {
    for m in place(&text_editor()).into_iter().chain(place(&loupe(true))).chain(place(&papers(true))) {
        assert_eq!(m.kind, Kind::Submenu);
        assert_eq!(m.provenance, "layout");
        assert!(["File", "Edit", "View", "Window", "Help"].contains(&m.label.as_str()));
        for i in &m.children {
            assert_eq!(i.kind, Kind::Item, "{}", i.label);
            assert!(i.enabled && !i.sources.is_empty() && i.provenance.starts_with("layout:"));
        }
    }
}

#[test]
fn accelerators_are_written_the_way_the_extension_reads_them() {
    assert_eq!(canonical("<control>n").as_deref(), Some("<Primary>n"));
    assert_eq!(canonical("<ctrl><shift>Page_Down").as_deref(), Some("<Primary><Shift>Page_Down"));
    assert_eq!(canonical("<Shift><Ctrl>S").as_deref(), Some("<Primary><Shift>s"));
    assert_eq!(canonical("<Ctrl>plus plus").as_deref(), Some("<Primary>plus"));
    assert_eq!(canonical("<alt>P Back").as_deref(), Some("<Alt>p"));
    assert_eq!(canonical("<Mod1><Super>F2").as_deref(), Some("<Alt><Super>F2"));
    assert_eq!(canonical("<Primary>question").as_deref(), Some("<Primary>question"));
    assert_eq!(canonical("F11").as_deref(), Some("F11"));
    assert_eq!(canonical(""), None);
    assert_eq!(canonical("   "), None);
    assert_eq!(canonical("<Hyper>s"), None);
    assert_eq!(canonical("<Primary>"), None);
    assert_eq!(canonical("<Primary"), None);
    assert_eq!(canonical("<Primary>?"), None);
    // L1-7: every alternative is tried, in order, until one parses.
    assert_eq!(canonical("<ctrl>? <ctrl>question").as_deref(), Some("<Primary>question"));
    assert_eq!(canonical("<Hyper>s <Primary> <alt>Left").as_deref(), Some("<Alt>Left"));
    assert_eq!(canonical("<Hyper>s <Primary>?"), None);
}

#[test]
fn a_title_whose_first_accelerator_does_not_parse_gives_the_next() {
    let i = input(vec![], accel_shortcuts(&[("Show help", "<ctrl>? F1")]), vec![]);
    assert_eq!(item(&i, "Help").sources, vec![keys("F1")]);
}

#[test]
fn names_without_one_plain_scope_place_nothing() {
    // L1-6: `*.save` needs `scope.save`; an empty or dotted scope is not one.
    let odd = input(listed(&[".save", "x.delete.save", "a..save"]), vec![], vec![]);
    assert!(place(&odd).is_empty(), "{:?}", layout(&odd));
    assert_eq!(item(&input(listed(&["doc.save"]), vec![], vec![]), "Save").sources[0], atspi("doc.save"));
}
