use super::avail::{choose, Avail, Availability, Exported};
use super::wire::{from_wire, to_wire, Origin};
use super::{Item, Kind, Source, Toggle};
use crate::model::MenuItem;

fn wire(item_type: &str, label: &str) -> MenuItem {
    MenuItem {
        label: label.into(),
        item_type: item_type.into(),
        enabled: true,
        ..MenuItem::default()
    }
}

/// Every source is there and enabled.
struct All;
impl Availability for All {
    fn check(&self, _: &Item, _: &Source) -> Avail {
        Avail::Enabled
    }
}

/// Fixed answers by source kind, for `choose`.
struct Fixed(Vec<(Source, Avail)>);
impl Availability for Fixed {
    fn check(&self, _: &Item, source: &Source) -> Avail {
        self.0.iter().find(|(s, _)| s == source).map_or(Avail::Missing, |(_, a)| *a)
    }
}

// --- from_wire ---

#[test]
fn gmenu_leaf_becomes_an_item_run_by_its_action_with_its_state() {
    let mut mi = wire("item", "Show Grid");
    mi.id = "g:win.grid".into();
    mi.action = "win.grid".into();
    mi.accel = "<Primary>g".into();
    mi.enabled = false;
    mi.toggle_type = "checkmark".into();
    mi.toggle_state = Some(true);
    let item = from_wire(&mi, Origin::GMenu);
    assert_eq!(item.kind, Kind::Item);
    assert_eq!(item.sources, vec![Source::GMenu { action: "win.grid".into(), target: None }]);
    assert_eq!(item.accel, "<Primary>g");
    assert!(!item.enabled);
    assert_eq!(item.toggle, Some(Toggle::Check(true)));
    assert_eq!(item.provenance, "gmenu");
    assert_eq!(item.action_name(), Some("win.grid"));
}

#[test]
fn gmenu_leaf_without_action_has_no_source() {
    let item = from_wire(&wire("item", "Label only"), Origin::GMenu);
    assert!(item.sources.is_empty());
    assert_eq!(item.action_name(), None);
}

#[test]
fn gmenu_submenu_keeps_its_lazy_g_id() {
    let mut mi = wire("submenu", "Recent");
    mi.submenu_id = "g:7".into();
    let item = from_wire(&mi, Origin::GMenu);
    assert_eq!(item.kind, Kind::Submenu);
    assert_eq!(item.submenu_id, "g:7");
    assert!(item.children.is_empty());
}

#[test]
fn dbusmenu_items_are_run_by_id_and_keep_their_prefetched_tree() {
    let mut leaf = wire("item", "Copy");
    leaf.id = "d:12".into();
    leaf.action = "12".into();
    leaf.accel = "Ctrl+C".into();
    let mut sub = wire("submenu", "Edit");
    sub.id = "d:3".into();
    sub.submenu_id = "d:3".into();
    sub.children = vec![leaf, wire("separator", "")];
    let item = from_wire(&sub, Origin::Dbusmenu);
    assert_eq!(item.submenu_id, "d:3");
    assert_eq!(item.children[0].sources, vec![Source::Dbusmenu { id: 12 }]);
    assert_eq!(item.children[0].accel, "Ctrl+C");
    assert!(item.children[1].is_separator());
}

#[test]
fn dbusmenu_leaf_with_a_bad_id_has_no_source() {
    let mut leaf = wire("item", "Odd");
    leaf.id = "d:x".into();
    assert!(from_wire(&leaf, Origin::Dbusmenu).sources.is_empty());
}

#[test]
fn curated_sources_keep_the_extensions_url_exec_accel_order() {
    let mut mi = wire("item", "Docs");
    mi.url = "https://example.org".into();
    mi.exec = "true".into();
    mi.accel = "F1".into();
    let item = from_wire(&mi, Origin::Curated);
    assert_eq!(
        item.sources,
        vec![
            Source::Url("https://example.org".into()),
            Source::Exec("true".into()),
            Source::Keys { accel: "F1".into() },
        ]
    );
    assert_eq!(item.keystroke(), Some("F1"));
}

#[test]
fn radio_state_and_missing_toggle_state() {
    let mut mi = wire("item", "Dark");
    mi.toggle_type = "radio".into();
    assert_eq!(from_wire(&mi, Origin::GMenu).toggle, Some(Toggle::Radio(false)));
}

// --- choose ---

#[test]
fn first_enabled_source_wins_and_missing_ones_are_skipped() {
    let item = Item::item("Save")
        .with_source(Source::AtspiAction { name: "page.save".into() })
        .with_source(Source::Keys { accel: "<Primary>s".into() });
    let avail = Fixed(vec![(Source::Keys { accel: "<Primary>s".into() }, Avail::Enabled)]);
    let (source, enabled) = choose(&item, &avail);
    assert_eq!(source, Some(&Source::Keys { accel: "<Primary>s".into() }));
    assert!(enabled);
}

#[test]
fn a_disabled_source_disables_the_item_without_falling_back() {
    let action = Source::GMenu { action: "win.undo".into(), target: None };
    let item = Item::item("Undo").with_source(action.clone()).with_source(Source::Keys {
        accel: "<Primary>z".into(),
    });
    let avail = Fixed(vec![(action.clone(), Avail::Disabled)]);
    assert_eq!(choose(&item, &avail), (Some(&action), false));
}

#[test]
fn no_available_source_disables_the_item() {
    let item = Item::item("Ghost").with_source(Source::Gtk3Node { path: "/1/2".into() });
    assert_eq!(choose(&item, &Exported), (None, false));
    assert_eq!(choose(&Item::item("Nothing"), &Exported), (None, false));
}

#[test]
fn exported_availability_follows_the_items_reported_state() {
    let mut item = Item::item("Copy").with_source(Source::Dbusmenu { id: 4 });
    assert_eq!(Exported.check(&item, &item.sources[0]), Avail::Enabled);
    item.enabled = false;
    assert_eq!(Exported.check(&item, &item.sources[0]), Avail::Disabled);
    let empty = Source::GMenu { action: String::new(), target: None };
    assert_eq!(Exported.check(&item, &empty), Avail::Missing);
    assert_eq!(Exported.check(&item, &Source::Keys { accel: String::new() }), Avail::Missing);
    assert_eq!(Exported.check(&item, &Source::Url(String::new())), Avail::Missing);
    let later = Source::GtkAction { name: "app.about".into(), target: None };
    assert_eq!(Exported.check(&item, &later), Avail::Missing);
}

// --- to_wire ---

fn leaf(source: Source) -> MenuItem {
    to_wire(&Item::item("X").with_source(source), &All)
}

#[test]
fn ids_carry_the_prefix_of_the_chosen_source() {
    let cases = [
        (Source::GMenu { action: "app.save".into(), target: None }, "g:app.save", "app.save"),
        (Source::Dbusmenu { id: 9 }, "d:9", "9"),
        (Source::GtkAction { name: "win.print".into(), target: None }, "x:win.print", "win.print"),
        (Source::AtspiAction { name: "page.save".into() }, "a:page.save", "page.save"),
        (Source::Gtk3Node { path: "/0/3/1".into() }, "n:/0/3/1", "/0/3/1"),
    ];
    for (source, id, action) in cases {
        let mi = leaf(source);
        assert_eq!((mi.id.as_str(), mi.action.as_str()), (id, action));
        assert!(mi.enabled);
    }
}

#[test]
fn keystroke_url_and_exec_items_carry_only_their_field() {
    let keys = leaf(Source::Keys { accel: "<Primary>z".into() });
    assert_eq!((keys.id.as_str(), keys.action.as_str(), keys.accel.as_str()), ("", "", "<Primary>z"));
    let url = leaf(Source::Url("https://x.org".into()));
    assert_eq!((url.id.as_str(), url.url.as_str()), ("", "https://x.org"));
    let exec = leaf(Source::Exec("true".into()));
    assert_eq!((exec.id.as_str(), exec.exec.as_str()), ("", "true"));
}

#[test]
fn a_disabled_item_is_sent_disabled_and_its_fallback_keystroke_is_not_shown() {
    let mut item = Item::item("Undo")
        .with_source(Source::GMenu { action: "win.undo".into(), target: None })
        .with_source(Source::Keys { accel: "<Primary>z".into() });
    item.enabled = false;
    let mi = to_wire(&item, &Exported);
    assert!(!mi.enabled);
    assert_eq!(mi.id, "g:win.undo");
    // The action runs (or greys out) the item; the keystroke is a guess
    // kept as a fallback source, not the app's accelerator (R2-1).
    assert_eq!(mi.accel, "");
}

#[test]
fn builtins_serialize_with_their_name_and_no_empty_fields() {
    let mi = to_wire(&Item::builtin("hide-app", "Hide Foo"), &Exported);
    let json: serde_json::Value = serde_json::to_value(&mi).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"id": "", "label": "Hide Foo", "type": "builtin", "enabled": true, "builtin": "hide-app"})
    );
}

#[test]
fn submenus_and_toggles_render() {
    let mut sub = Item::submenu("Recent", vec![Item::separator()]);
    sub.submenu_id = "d:5".into();
    let mi = to_wire(&sub, &Exported);
    assert_eq!((mi.id.as_str(), mi.submenu_id.as_str(), mi.item_type.as_str()), ("d:5", "d:5", "submenu"));
    assert_eq!(mi.children[0].item_type, "separator");

    let mut item = Item::item("Bold").with_source(Source::Dbusmenu { id: 1 });
    item.toggle = Some(Toggle::Radio(true));
    let mi = to_wire(&item, &Exported);
    assert_eq!((mi.toggle_type.as_str(), mi.toggle_state), ("radio", Some(true)));
}
