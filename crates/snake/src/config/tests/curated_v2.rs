//! Format 2: what a valid file loads into.

use super::{curated, menus};
use crate::config::curated::Format;
use crate::menu::{Item, Kind, MenuRole, Source};

fn gtk(name: &str) -> Source {
    Source::GtkAction { name: name.into(), target: None }
}

fn atspi(name: &str) -> Source {
    Source::AtspiAction { name: name.into() }
}

fn keys(accel: &str) -> Source {
    Source::Keys { accel: accel.into() }
}

/// Every item in `items` and below, depth first.
fn all(items: &[Item]) -> Vec<&Item> {
    items.iter().flat_map(|i| std::iter::once(i).chain(all(&i.children))).collect()
}

const FULL: &str = r#"{
  "format": 2,
  "menus": [
    {"role": "app", "items": [{"label": "About Foo", "sources": [{"action": "app.about"}]}]},
    {"role": "file", "label": "File", "items": [
      {"label": "New", "accel": "<Primary>n"},
      "---",
      {"label": "Export", "items": [
        {"label": "As PDF", "sources": [{"action": "win.export", "target": "pdf"}]},
        {"label": "Deeper", "items": [{"label": "Leaf", "accel": "F5"}]}
      ]}
    ]},
    {"role": "edit", "label": "Edit", "items": [{"label": "Find", "accel": "<Primary>f"}]},
    {"role": "view", "label": "View", "items": [{"label": "Zoom In", "accel": "<Primary>plus"}]},
    {"role": "none", "label": "Bookmarks", "items": [{"label": "Docs", "sources": [{"url": "https://example.org/"}]}]},
    {"role": "window", "label": "Window", "items": [{"label": "Next Tab", "accel": "<Primary>Tab"}]},
    {"role": "help", "label": "Help", "items": [{"label": "Report", "sources": [{"exec": "foo --report"}]}]}
  ]
}"#;

#[test]
fn a_full_menu_set_loads_with_its_roles_labels_and_structure() {
    let c = curated(FULL);
    assert_eq!(c.format, Format::V2);
    assert_eq!(c.path.to_str(), Some("test.json"));
    let roles: Vec<_> = c.menus.iter().map(|m| m.role).collect();
    use MenuRole::*;
    assert_eq!(roles, [App, File, Edit, View, Own, Window, Help].map(Some));
    let labels: Vec<_> = c.menus.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(labels, ["", "File", "Edit", "View", "Bookmarks", "Window", "Help"]);
    assert!(c.menus.iter().all(|m| m.kind == Kind::Submenu));

    let file = &c.menus[1].children;
    assert_eq!(file.len(), 3);
    assert_eq!(file[0], Item::keys("New", "<Primary>n").with_provenance("curated"));
    assert!(file[1].is_separator());
    let export = &file[2];
    assert_eq!((export.kind.clone(), export.label.as_str()), (Kind::Submenu, "Export"));
    assert_eq!(export.children[1].children[0].label, "Leaf");
    assert_eq!(export.children[1].children[0].sources, [keys("F5")]);
    // Only top-level menus carry a role.
    assert!(all(file).iter().all(|i| i.role.is_none()));
}

#[test]
fn every_item_is_curated_and_enabled_with_no_lazy_submenu_id() {
    let menus = menus(FULL);
    for item in all(&menus) {
        assert_eq!(item.provenance, "curated", "{item:?}");
        assert!(item.enabled);
        assert!(item.submenu_id.is_empty());
        assert!(item.toggle.is_none());
    }
}

#[test]
fn sources_keep_their_order_and_an_action_is_tried_exported_then_atspi() {
    let m = menus(
        r#"{"format": 2, "menus": [{"role": "none", "label": "M", "items": [
            {"label": "A", "sources": [{"exec": "x"}, {"keys": "<Alt>a"}, {"action": "win.a"}, {"url": "u:"}]},
            {"label": "B", "sources": [{"action": "page.save"}, {"keys": "<Primary>s"}, {"action": "app.save"}]}
        ]}]}"#,
    );
    let items = &m[0].children;
    assert_eq!(items[0].sources, [Source::Exec("x".into()), keys("<Alt>a"), gtk("win.a"), atspi("win.a"), Source::Url("u:".into())]);
    // AT-SPI never lists app. actions: exported only (M1b-4).
    assert_eq!(items[1].sources, [gtk("page.save"), atspi("page.save"), keys("<Primary>s"), gtk("app.save")]);
    assert_eq!(items[1].action_name(), Some("page.save"));
}

#[test]
fn an_action_with_a_target_is_only_an_exported_action() {
    let m = menus(r#"{"format": 2, "menus": [{"role": "view", "label": "V", "items": [
        {"label": "Grid", "sources": [{"action": "win.view-as", "target": "grid"}]}]}]}"#);
    assert_eq!(
        m[0].children[0].sources,
        [Source::GtkAction { name: "win.view-as".into(), target: Some("grid".into()) }]
    );
}

#[test]
fn a_target_is_plain_text_for_the_parameter_type() {
    // M1-3: snake reads the text by the action's basic parameter type, so
    // numbers, booleans and strings with inner quotes or spaces are kept.
    // M1-7: so is plain text that only starts like GVariant text.
    for target in [
        "5", "-1", "true", "2.5", "it's", "a 'b'", "'", "int32", "@here", "@channel", "double click", "uint32 port",
        "int32 five", "'a' and 'b'", "@as soon as", "@u later",
    ] {
        let text = format!(r#"{{"format": 2, "menus": [{{"role": "none", "label": "M", "items": [
            {{"label": "X", "sources": [{{"action": "win.x", "target": {target:?}}}]}}]}}]}}"#);
        assert_eq!(menus(&text)[0].children[0].sources, [Source::GtkAction { name: "win.x".into(), target: Some(target.into()) }]);
    }
}

#[test]
fn the_accel_is_shown_and_tried_last_unless_a_keys_source_is_listed() {
    let m = menus(r#"{"format": 2, "menus": [{"role": "file", "label": "File", "items": [
        {"label": "Save", "accel": "<Primary>s", "sources": [{"action": "win.save"}, {"url": "u:"}]},
        {"label": "Quit", "accel": "<Primary>q", "sources": [{"keys": "<Alt>F4"}, {"action": "app.quit"}]},
        {"label": "Print", "accel": "<Primary>p"}
    ]}]}"#);
    let items = &m[0].children;
    assert_eq!(items[0].accel, "<Primary>s");
    assert_eq!(items[0].sources, [gtk("win.save"), atspi("win.save"), Source::Url("u:".into()), keys("<Primary>s")]);
    // A listed keystroke is the only one: the accel is only shown.
    assert_eq!(items[1].accel, "<Primary>q");
    assert_eq!(items[1].sources, [keys("<Alt>F4"), gtk("app.quit")]);
    assert_eq!(items[2].sources, [keys("<Primary>p")]);
}

#[test]
fn an_item_run_only_by_sources_shows_no_accel() {
    let m = menus(r#"{"format": 2, "menus": [{"role": "help", "label": "Help", "items": [
        {"label": "Docs", "sources": [{"url": "https://example.org/"}]}]}]}"#);
    assert_eq!(m[0].children[0].accel, "");
    assert_eq!(m[0].children[0].keystroke(), None);
}

#[test]
fn underscore_fields_are_comments_at_every_level() {
    let m = menus(r#"{"format": 2, "_about": "x", "menus": [{"role": "edit", "_why": 1, "label": "Edit", "items": [
        {"label": "Find", "accel": "<Primary>f", "_note": ["any", "json"], "sources": [{"keys": "<Primary>f", "_k": true}]},
        {"label": "Sub", "_s": null, "items": ["---", {"label": "In", "accel": "F2"}]}
    ]}]}"#);
    assert_eq!(m[0].children[0].sources, [keys("<Primary>f")]);
    assert_eq!(m[0].children[1].children.len(), 2);
}

#[test]
fn the_app_menu_may_have_a_label_and_menus_may_share_a_role() {
    let m = menus(r#"{"format": 2, "menus": [
        {"role": "app", "label": "Foo", "items": [{"label": "A", "accel": "F1"}]},
        {"role": "file", "label": "File", "items": [{"label": "B", "accel": "F2"}]},
        {"role": "file", "label": "Document", "items": [{"label": "C", "accel": "F3"}]}
    ]}"#);
    assert_eq!(m[0].label, "Foo");
    assert_eq!(m.iter().map(|m| m.role).collect::<Vec<_>>(), [MenuRole::App, MenuRole::File, MenuRole::File].map(Some));
}

#[test]
fn the_app_menu_label_may_be_blank() {
    // AppName shows the app's name, so its label is never shown (M1-2 asks
    // only the other menus for a real label).
    let m = menus(r#"{"format": 2, "menus": [{"role": "app", "label": " ", "items": [{"label": "A", "accel": "F1"}]}]}"#);
    assert_eq!(m[0].role, Some(MenuRole::App));
}

#[test]
fn accelerators_in_gtk_syntax_are_accepted() {
    for accel in ["F11", "<Primary>plus", "<Primary><Shift>Tab", "<Alt>Left", "<Control>KP_Add", "<Super>space", "a"] {
        let text = format!(r#"{{"format": 2, "menus": [{{"role": "none", "label": "M", "items": [{{"label": "X", "accel": "{accel}"}}]}}]}}"#);
        assert_eq!(menus(&text)[0].children[0].accel, accel);
    }
}
