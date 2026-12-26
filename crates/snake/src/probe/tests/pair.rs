//! Pairing the opened dialog with its `.ui`.

use super::super::pair::{pair, Key};
use super::super::read::{ShownItem, ShownSection};
use crate::harvest::shortcuts::{dialog_sections, DialogSection};
use crate::harvest::xml;

/// A Nautilus-shaped dialog: a titled section, untitled ones, an RTL
/// pair, accelerator-only items and action-only items.
const UI: &str = r#"<interface><object class="AdwShortcutsDialog" id="shortcuts_dialog">
<child><object class="AdwShortcutsSection"><property name="title" translatable="yes">Actions</property>
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Open</property><property name="accelerator">Return &lt;Primary&gt;O</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Open Current Folder Menu</property><property name="action-name">win.current-location-menu</property></object></child>
</object></child>
<child><object class="AdwShortcutsSection">
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Undo</property><property name="action-name">win.undo</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Redo</property><property name="action-name">win.redo</property></object></child>
</object></child>
<child><object class="AdwShortcutsSection"><property name="title" translatable="yes">Navigation</property>
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Go Back</property><property name="accelerator">&lt;alt&gt;Left</property><property name="direction">1</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Go Back</property><property name="accelerator">&lt;alt&gt;Right</property><property name="direction">2</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Move Tab Left</property><property name="action-name">win.tab-move-left</property></object></child>
</object></child>
<child><object class="AdwShortcutsSection"><property name="title" translatable="yes">App</property>
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Show Preferences</property><property name="action-name">app.preferences</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title" translatable="yes">Close Window or Tab</property><property name="action-name">win.close-current-view</property></object></child>
</object></child>
</object></interface>"#;

fn ui(text: &str) -> Vec<DialogSection> {
    dialog_sections(&xml::parse(text).unwrap()).expect("an AdwShortcutsDialog")
}

fn item(title: &str, label: &str, alternatives: usize) -> ShownItem {
    ShownItem {
        title: title.into(),
        label: label.into(),
        alternatives,
    }
}

fn section(title: &str, items: Vec<ShownItem>) -> ShownSection {
    ShownSection {
        title: title.into(),
        items,
    }
}

/// What the dialog shows for `UI` (Go Back's RTL item hidden).
fn shown() -> Vec<ShownSection> {
    vec![
        section(
            "Actions",
            vec![
                item("Open", "Return Ctrl+O", 2),
                item("Open Current Folder Menu", "F10", 1),
            ],
        ),
        section(
            "",
            vec![item("Undo", "Ctrl+Z", 1), item("Redo", "Shift+Ctrl+Z", 1)],
        ),
        section(
            "Navigation",
            vec![
                item("Go Back", "Alt+Left", 1),
                item("Move Tab Left", "Shift+Ctrl+Page Up", 1),
            ],
        ),
        section(
            "App",
            vec![
                item("Show Preferences", "Ctrl+,", 1),
                item("Close Window or Tab", "Ctrl+W", 1),
            ],
        ),
    ]
}

fn key(action: &str, accel: &str) -> Key {
    Key {
        action: action.into(),
        target: None,
        accel: accel.into(),
    }
}

#[test]
fn the_ui_reads_by_section_with_right_to_left_items_left_out() {
    let sections = ui(UI);
    let titles: Vec<Option<&str>> = sections.iter().map(|s| s.title.as_deref()).collect();
    assert_eq!(
        titles,
        [Some("Actions"), None, Some("Navigation"), Some("App")]
    );
    let nav: Vec<&str> = sections[2].items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(nav, ["Go Back", "Move Tab Left"]);
    assert_eq!(
        sections[2].items[0].accelerator.as_deref(),
        Some("<alt>Left")
    );
    // Only an AdwShortcutsDialog has sections to read.
    let other = r#"<interface><object class="GtkShortcutsWindow"/></interface>"#;
    assert_eq!(dialog_sections(&xml::parse(other).unwrap()), None);
    let template = r#"<interface><template class="AppShortcuts" parent="AdwShortcutsDialog"><child><object class="AdwShortcutsSection"/></child></template></interface>"#;
    assert_eq!(
        dialog_sections(&xml::parse(template).unwrap()).map(|s| s.len()),
        Some(1)
    );
}

#[test]
fn action_items_pair_by_order_within_sections_and_give_their_keys() {
    let p = pair(&ui(UI), &shown()).unwrap();
    assert_eq!(
        p.keys,
        [
            key("app.preferences", "<Primary>comma"),
            key("win.close-current-view", "<Primary>w"),
            key("win.current-location-menu", "F10"),
            key("win.redo", "<Primary><Shift>z"),
            key("win.tab-move-left", "<Primary><Shift>Page_Up"),
            key("win.undo", "<Primary>z"),
        ]
    );
    // Items with only an accelerator (Open, Go Back) give no key: their
    // keys are the app's files' and read from there.
    assert!(!p
        .keys
        .iter()
        .any(|k| k.accel == "Return" || k.accel == "<Alt>Left"));
    assert_eq!(p.lines.len(), 6);
    assert!(p
        .lines
        .contains(&r#"win.undo "Undo" shows "Ctrl+Z": <Primary>z"#.to_string()));
}

#[test]
fn a_shown_right_to_left_item_does_not_pair() {
    // A dialog that showed the RTL Go Back too has one item more.
    let mut s = shown();
    s[2].items.insert(1, item("Go Back", "Alt+Right", 1));
    let e = pair(&ui(UI), &s).unwrap_err();
    assert_eq!(
        e,
        r#"section 3 ("Navigation"): the dialog shows 3 items, the .ui has 2"#
    );
}

#[test]
fn a_title_that_differs_fails_the_whole_pairing() {
    let mut s = shown();
    s[1].items[1].title = "Redo Last".into();
    let e = pair(&ui(UI), &s).unwrap_err();
    assert_eq!(
        e,
        r#"section 2 ("") item 2: the dialog shows "Redo Last", the .ui says "Redo""#
    );
    // A translated title differs from the msgid as well.
    let mut s = shown();
    s[3].items[0].title = "Préférences".into();
    assert!(pair(&ui(UI), &s).is_err());
    // Two items swapped: nothing is guessed.
    let mut s = shown();
    s[1].items.swap(0, 1);
    assert!(pair(&ui(UI), &s).is_err());
}

#[test]
fn sections_must_agree_in_number_and_title() {
    let mut s = shown();
    s.pop();
    let e = pair(&ui(UI), &s).unwrap_err();
    assert_eq!(e, "the dialog shows 3 sections, its .ui has 4");
    let mut s = shown();
    s[0].title = "Files".into();
    let e = pair(&ui(UI), &s).unwrap_err();
    assert_eq!(e, r#"section 1 ("Actions"): the dialog titles it "Files""#);
    let mut s = shown();
    s[1].title = "Edit".into();
    assert!(pair(&ui(UI), &s).is_err());
}

#[test]
fn an_action_item_with_no_key_or_an_unreadable_one_gives_nothing() {
    let mut s = shown();
    s[1].items[0] = item("Undo", "No Shortcut", 0);
    s[1].items[1] = item("Redo", "Meta+Z", 1);
    let p = pair(&ui(UI), &s).unwrap();
    assert!(!p
        .keys
        .iter()
        .any(|k| k.action == "win.undo" || k.action == "win.redo"));
    assert_eq!(p.keys.len(), 4);
    assert!(p
        .lines
        .contains(&r#"win.undo "Undo" shows "No Shortcut": no key at runtime"#.to_string()));
    assert!(p
        .lines
        .iter()
        .any(|l| l.starts_with(r#"win.redo "Redo" shows "Meta+Z": not recorded"#)));
}

const TWICE: &str = r#"<interface><object class="AdwShortcutsDialog"><child><object class="AdwShortcutsSection">
  <child><object class="AdwShortcutsItem"><property name="title">Close Current Document Window</property><property name="action-name">win.close</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title">Close Window</property><property name="action-name">win.close</property></object></child>
</object></child></object></interface>"#;

#[test]
fn two_items_for_one_action_give_one_key_or_none_when_they_differ() {
    let shown_with = |a: &str, b: &str| {
        vec![section(
            "",
            vec![
                item("Close Current Document Window", a, 1),
                item("Close Window", b, 1),
            ],
        )]
    };
    let p = pair(&ui(TWICE), &shown_with("Ctrl+W", "Ctrl+W")).unwrap();
    assert_eq!(p.keys, [key("win.close", "<Primary>w")]);
    let p = pair(&ui(TWICE), &shown_with("Ctrl+W", "Ctrl+Q")).unwrap();
    assert!(p.keys.is_empty(), "{:?}", p.keys);
    assert!(p.lines.iter().any(|l| l.contains("items disagree")));
}

const TARGETS: &str = r#"<interface><object class="AdwShortcutsDialog"><child><object class="AdwShortcutsSection">
  <child><object class="AdwShortcutsItem"><property name="title">Zoom In</property><property name="action-name">win.zoom::in</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title">Fit Width</property><property name="action-name">doc.sizing-mode</property><property name="action-target">'fit-width'</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title">Page 5</property><property name="action-name">doc.page</property><property name="action-target">int32 5</property></object></child>
  <child><object class="AdwShortcutsItem"><property name="title">Bad</property><property name="action-name">not an action</property></object></child>
</object></child></object></interface>"#;

#[test]
fn targets_are_kept_plain_and_others_are_not_recorded() {
    let s = vec![section(
        "",
        vec![
            item("Zoom In", "Ctrl++", 1),
            item("Fit Width", "W", 1),
            item("Page 5", "Ctrl+5", 1),
            item("Bad", "Ctrl+B", 1),
        ],
    )];
    let p = pair(&ui(TARGETS), &s).unwrap();
    let with = |action: &str, target: &str, accel: &str| Key {
        action: action.into(),
        target: Some(target.into()),
        accel: accel.into(),
    };
    assert_eq!(
        p.keys,
        [
            with("doc.sizing-mode", "fit-width", "w"),
            with("win.zoom", "in", "<Primary>plus")
        ]
    );
    assert!(p
        .lines
        .iter()
        .any(|l| l.contains("int32 5") && l.contains("not recorded")));
    assert!(p
        .lines
        .iter()
        .any(|l| l.contains("\"not an action\" is not an action name")));
}
