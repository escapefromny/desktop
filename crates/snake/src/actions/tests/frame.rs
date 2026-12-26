//! The standard app menu in the K1 frame, and its items rendered with live
//! enabled and toggle state by the exported-action provider.

use super::{exported, ov, plain, stateful, table};
use crate::actions::avail::{uses_actions, Live};
use crate::actions::standard::{standard_menus, with_defaults};
use crate::actions::ActionTable;
use crate::defaults::build_default_menus;
use crate::frame::{build, Frame, FrameInput};
use crate::menu::avail::{Avail, Availability, Exported};
use crate::menu::wire::{from_wire, Origin};
use crate::menu::{Item, Kind, Source, Toggle};
use crate::model::MenuItem;

fn frame(menus: Vec<Item>) -> Frame {
    build(&FrameInput { app_name: "Fake".into(), menus, layout: vec![], homepage: None, ..FrameInput::default() })
}

fn render(frame: &Frame, key: &str, avail: &dyn Availability) -> Vec<MenuItem> {
    frame.render(&format!("k:{key}"), avail).unwrap()
}

fn labels(items: &[MenuItem]) -> Vec<String> {
    items
        .iter()
        .map(|i| match i.item_type.as_str() {
            "separator" => "—".into(),
            "builtin" => format!("[{}]", i.builtin),
            _ => i.label.clone(),
        })
        .collect()
}

fn entry<'a>(items: &'a [MenuItem], label: &str) -> &'a MenuItem {
    items.iter().find(|i| i.label == label).unwrap_or_else(|| panic!("no {label} in {:?}", labels(items)))
}

const APP: &[&str] = &[
    "app.about", "app.preferences", "app.quit", "app.new-window", "win.close", "win.undo", "win.redo",
    "win.fullscreen", "win.show-help-overlay", "app.help", "app.kill", "app.power-off",
];

fn step_five(t: &ActionTable) -> Frame {
    let defaults = build_default_menus().iter().map(|m| from_wire(m, Origin::Curated)).collect();
    frame(with_defaults(standard_menus(t), defaults))
}

#[test]
fn standard_items_land_in_their_frame_menus() {
    let t = exported(APP);
    let f = step_five(&t);
    let live = Live { table: t };
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);

    let app = render(&f, "app", &live);
    // Quit is the shell's builtin; the app's app.quit merges into it (R3-3).
    assert_eq!(labels(&app), ["About", "Preferences", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!((entry(&app, "About").id.as_str(), entry(&app, "About").action.as_str()), ("x:app.about", "app.about"));
    assert_eq!(entry(&app, "Preferences").id, "x:app.preferences");
    assert!(!app.iter().any(|i| i.id == "x:app.quit"));

    let file = render(&f, "file", &live);
    assert_eq!(labels(&file), ["New Window", "—", "Open", "—", "Save", "Save As", "—", "Close Window"]);
    assert_eq!(entry(&file, "New Window").id, "x:app.new-window");
    assert_eq!(entry(&file, "Close Window").id, "x:win.close");

    // Undo and Redo take the baseline's place, once each.
    let edit = render(&f, "edit", &live);
    assert_eq!(labels(&edit), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Find"]);
    assert_eq!(entry(&edit, "Undo").id, "x:win.undo");
    assert_eq!(entry(&edit, "Redo").id, "x:win.redo");
    assert_eq!(entry(&edit, "Cut").accel, "<Primary>x");

    let view = render(&f, "view", &live);
    assert_eq!(labels(&view), ["Zoom In", "Zoom Out", "Reset Zoom", "—", "Fullscreen"]);
    assert_eq!(entry(&view, "Fullscreen").id, "x:win.fullscreen");

    let help = render(&f, "help", &live);
    assert_eq!(labels(&help), ["Keyboard Shortcuts", "Help"]);
    assert_eq!(entry(&help, "Keyboard Shortcuts").id, "x:win.show-help-overlay");
    assert_eq!(entry(&help, "Help").id, "x:app.help");

    // Nothing the table does not name, anywhere in the frame.
    for key in f.keys() {
        let json = serde_json::to_string(&render(&f, key, &live)).unwrap();
        assert!(!json.contains("kill") && !json.contains("power-off"), "{key}: {json}");
    }
}

#[test]
fn live_state_decides_enabled_and_falls_back_to_the_keystroke() {
    let f = step_five(&exported(APP));
    // The app now reports Undo disabled, Redo gone, and Quit needing a
    // parameter (so it cannot be called from a standard item).
    let mut t = exported(APP);
    t.0.insert("win.undo".into(), plain(false));
    t.0.remove("win.redo");
    t.0.insert("app.quit".into(), stateful("s", ov("")));
    let live = Live { table: t };

    let edit = render(&f, "edit", &live);
    let undo = entry(&edit, "Undo");
    assert_eq!((undo.id.as_str(), undo.enabled), ("x:win.undo", false));
    let redo = entry(&edit, "Redo");
    assert_eq!((redo.id.as_str(), redo.accel.as_str(), redo.enabled), ("", "<Primary><Shift>z", true));
    // Quit is the builtin whatever the app's quit action says (R3-3).
    let app = render(&f, "app", &live);
    assert_eq!(app.last().map(|i| (i.item_type.as_str(), i.builtin.as_str())), Some(("builtin", "quit-app")));

    // About has no keystroke: without its action it is shown disabled.
    let gone = Live { table: ActionTable::default() };
    let about = entry(&render(&f, "app", &gone), "About").clone();
    assert_eq!((about.id.as_str(), about.enabled), ("", false));
}

#[test]
fn toggles_follow_the_actions_state() {
    let f = step_five(&exported(APP));
    let mut t = exported(APP);
    t.0.insert("win.fullscreen".into(), stateful("", ov(true)));
    let on = entry(&render(&f, "view", &Live { table: t.clone() }), "Fullscreen").clone();
    assert_eq!((on.toggle_type.as_str(), on.toggle_state), ("checkmark", Some(true)));
    t.0.insert("win.fullscreen".into(), stateful("", ov(false)));
    let off = entry(&render(&f, "view", &Live { table: t.clone() }), "Fullscreen").clone();
    assert_eq!((off.toggle_type.as_str(), off.toggle_state), ("checkmark", Some(false)));
    // Stateless: no toggle. Gone: the keystroke runs it, without a toggle.
    t.0.insert("win.fullscreen".into(), plain(true));
    assert_eq!(entry(&render(&f, "view", &Live { table: t.clone() }), "Fullscreen").toggle_type, "");
    t.0.remove("win.fullscreen");
    let gone = entry(&render(&f, "view", &Live { table: t }), "Fullscreen").clone();
    assert_eq!((gone.toggle_type.as_str(), gone.toggle_state, gone.accel.as_str()), ("", None, "F11"));
}

fn radio(target: &str) -> Item {
    Item::item(target).with_source(Source::GtkAction { name: "win.mode".into(), target: Some(target.into()) })
}

#[test]
fn radio_items_are_on_when_the_state_equals_their_target() {
    // Items with targets come from curated menus (M1); the frame renders
    // them with the provider the same way.
    let f = frame(vec![Item::submenu("Mode", vec![radio("light"), radio("dark"), radio("a::b")])]);
    let live = Live { table: table(&[("win.mode", stateful("s", ov("dark")))]) };
    let items = render(&f, "other:0", &live);
    let shown: Vec<_> = items.iter().map(|i| (i.id.as_str(), i.action.as_str(), i.toggle_type.as_str(), i.toggle_state)).collect();
    assert_eq!(shown, [
        ("x:win.mode::light", "win.mode", "radio", Some(false)),
        ("x:win.mode::dark", "win.mode", "radio", Some(true)),
        ("x:win.mode::a::b", "win.mode", "radio", Some(false)),
    ]);
    let live = Live { table: table(&[("win.mode", stateful("s", ov("a::b")))]) };
    assert_eq!(render(&f, "other:0", &live)[2].toggle_state, Some(true));
}

#[test]
fn other_sources_are_answered_as_before() {
    let live = Live::default();
    let gm = Item::item("Save").with_source(Source::GMenu { action: "app.save".into(), target: None });
    let gm_source = &gm.sources[0];
    assert_eq!(live.check(&gm, gm_source), Exported.check(&gm, gm_source));
    let keys = Item::keys("Copy", "<Primary>c");
    assert_eq!(live.check(&keys, &keys.sources[0]), Avail::Enabled);
    let mut checked = Item::keys("Grid", "<Primary>g");
    checked.toggle = Some(Toggle::Check(true));
    assert_eq!(live.toggle(&checked, checked.sources.first()), Some(Toggle::Check(true)));
    assert_eq!(live.toggle(&checked, None), Some(Toggle::Check(true)));
    // K1's provider still knows no exported actions.
    let x = Item::item("About").with_source(Source::GtkAction { name: "app.about".into(), target: None });
    assert_eq!(Exported.check(&x, &x.sources[0]), Avail::Missing);
}

#[test]
fn only_menus_with_exported_actions_need_the_table() {
    let x = Item::item("About").with_source(Source::GtkAction { name: "app.about".into(), target: None });
    assert!(uses_actions(std::slice::from_ref(&x)));
    assert!(uses_actions(&[Item::submenu("More", vec![Item::separator(), x])]));
    assert!(!uses_actions(&[Item::keys("Copy", "<Primary>c"), Item::builtin("show-all", "Show All")]));
    assert!(!uses_actions(&[]));
    assert_eq!(Item::separator().kind, Kind::Separator);
}
