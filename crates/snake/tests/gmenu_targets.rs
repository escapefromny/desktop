//! GMenuModel items with a target (P2-5), with a real snake and a fake app
//! on a private bus: Calculator's mode radios are one action, `win.mode`,
//! with a string parameter and the current mode as its state; each radio
//! item names the mode it selects as its `target`. Each item must be offered
//! under an id of its own, show its radio on only when the state is its
//! target, and activate the action with its target as the parameter.
//! Items without a target (checkmarks, plain actions) are unchanged.

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::actions::*;
use fake_app::client::*;
use fake_app::typed::*;
use fake_app::*;
use serde_json::Value as Json;

fn radio(label: &str, action: &str, target: impl Into<zbus::zvariant::Value<'static>>) -> Entry {
    with_target(item(label, action), target)
}

fn menus() -> Vec<Menu> {
    vec![
        (0, 0, vec![section(0, 1)]),
        (0, 1, vec![submenu("_Mode", 1, 0), submenu("_Format", 2, 0)]),
        (1, 0, vec![section(1, 1), section(3, 0)]),
        (
            1,
            1,
            vec![
                radio("_Basic", "win.mode", "basic"),
                radio("_Advanced", "win.mode", "advanced"),
                radio("_Financial", "win.mode", "financial"),
                submenu("More Modes", 4, 0),
            ],
        ),
        (3, 0, vec![item("Show _Grid", "win.show-grid"), item("_Frob", "app.frob")]),
        // A nested submenu, served by OpenSubmenu("g:4").
        (4, 0, vec![radio("_Programming", "win.mode", "programming")]),
        (
            2,
            0,
            vec![
                radio("Zoom 1", "win.zoom", 1i32),
                radio("Zoom 2", "win.zoom", 2i32),
                radio("Scientific On", "win.sci", true),
                radio("Scientific Off", "win.sci", false),
                // Targets that do not fit: text for an int32 action, one
                // for an action without a parameter, one for an action the
                // app does not export, and a type snake cannot pass on.
                radio("Zoom Big", "win.zoom", "big"),
                radio("Grid On", "win.show-grid", "on"),
                radio("Gone", "win.gone", "x"),
                radio("Pair", "win.pair", (1u32, 2u32)),
                // Text that parses as the action's int32: '2' is no int32 2
                // (an action no int32 radio targets, so nothing dedupes it).
                radio("Size Text 2", "win.size", "2"),
            ],
        ),
    ]
}

fn exports() -> Vec<(&'static str, Action)> {
    vec![
        ("win.mode", action(true, "s", Some(ov("basic")))),
        ("win.zoom", action(true, "i", Some(ov(2i32)))),
        ("win.size", action(true, "i", Some(ov(1i32)))),
        ("win.sci", action(true, "b", Some(ov(false)))),
        ("win.show-grid", action(true, "", Some(ov(true)))),
        ("app.frob", action(true, "", None)),
    ]
}

struct Setup {
    app: TypedGMenuApp,
    client: Client,
    _snake: Snake,
    _bus: Bus,
}

fn setup(tag: &str) -> Setup {
    let bus = Bus::new(tag);
    let snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = TypedGMenuApp::new(&bus.address, menus(), exports());
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();
    client.focus(&Window {
        app_id: "org.example.Calc",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    });
    Setup { app, client, _snake: snake, _bus: bus }
}

/// The frame menu (`k:...`) whose items include `label`.
fn menu_with(s: &Setup, label: &str) -> Vec<Json> {
    for key in ["k:app", "k:file", "k:edit", "k:view", "k:other:0", "k:other:1", "k:window", "k:help"] {
        let items = s.client.open(key);
        if items.iter().any(|i| i["label"] == label) {
            return items;
        }
    }
    panic!("no frame menu has {label}");
}

fn field<'a>(items: &'a [Json], labels: &[&str], key: &str) -> Vec<&'a Json> {
    labels.iter().map(|l| &entry(items, l)[key]).collect()
}

fn states(items: &[Json], labels: &[&str]) -> Vec<Option<bool>> {
    labels.iter().map(|l| entry(items, l)["toggle_state"].as_bool()).collect()
}

const MODES: [&str; 3] = ["Basic", "Advanced", "Financial"];
const TYPED: [&str; 4] = ["Zoom 1", "Zoom 2", "Scientific On", "Scientific Off"];

#[test]
fn each_radio_has_its_own_id() {
    let s = setup("gt-ids");
    let mode = menu_with(&s, "Basic");
    assert_eq!(field(&mode, &MODES, "id"), ["g:win.mode::basic", "g:win.mode::advanced", "g:win.mode::financial"]);
    assert_eq!(field(&mode, &MODES, "action"), ["win.mode", "win.mode", "win.mode"]);
    let more = entry(&mode, "More Modes")["submenu_id"].as_str().unwrap().to_string();
    assert_eq!(entry(&s.client.open(&more), "Programming")["id"], "g:win.mode::programming");
    let format = menu_with(&s, "Zoom 1");
    // GTK's `::` is a string target; other types say theirs (RB-6).
    assert_eq!(
        field(&format, &TYPED, "id"),
        ["g:win.zoom(int32 1)", "g:win.zoom(int32 2)", "g:win.sci(boolean true)", "g:win.sci(boolean false)"]
    );
    assert_eq!(field(&format, &TYPED, "action"), ["win.zoom", "win.zoom", "win.sci", "win.sci"]);
}

#[test]
fn only_the_radio_whose_target_is_the_state_is_on() {
    let s = setup("gt-states");
    let mode = menu_with(&s, "Basic");
    assert_eq!(field(&mode, &MODES, "toggle_type"), ["radio", "radio", "radio"]);
    assert_eq!(states(&mode, &MODES), [Some(true), Some(false), Some(false)]);

    // The state is read when the menu opens.
    s.app.set_state("win.mode", ov("advanced"));
    let mode = menu_with(&s, "Basic");
    assert_eq!(states(&mode, &MODES), [Some(false), Some(true), Some(false)]);

    // A nested submenu's radios, served by OpenSubmenu("g:4").
    let more = entry(&mode, "More Modes")["submenu_id"].as_str().unwrap().to_string();
    assert_eq!(entry(&s.client.open(&more), "Programming")["toggle_state"], false);
    s.app.set_state("win.mode", ov("programming"));
    assert_eq!(entry(&s.client.open(&more), "Programming")["toggle_state"], true);
    assert_eq!(states(&menu_with(&s, "Basic"), &MODES), [Some(false), Some(false), Some(false)]);

    // Targets of other types: an int32 and a boolean parameter.
    let format = menu_with(&s, "Zoom 1");
    assert_eq!(field(&format, &TYPED, "toggle_type"), ["radio", "radio", "radio", "radio"]);
    assert_eq!(states(&format, &TYPED), [Some(false), Some(true), Some(false), Some(true)]);
}

#[test]
fn items_without_a_target_are_unchanged() {
    let s = setup("gt-plain");
    let mode = menu_with(&s, "Show Grid");
    let grid = entry(&mode, "Show Grid");
    assert_eq!((grid["id"].as_str(), grid["action"].as_str()), (Some("g:win.show-grid"), Some("win.show-grid")));
    assert_eq!((grid["toggle_type"].as_str(), grid["toggle_state"].as_bool()), (Some("checkmark"), Some(true)));
    let frob = entry(&mode, "Frob");
    assert_eq!(frob["id"], "g:app.frob");
    assert!(frob.get("toggle_type").is_none_or(|t| t == ""), "{frob}");
}

#[test]
fn activating_a_radio_sends_its_target_and_forged_targets_are_refused() {
    let s = setup("gt-activate");
    menu_with(&s, "Basic");
    menu_with(&s, "Zoom 1");

    s.client.activate("g:win.mode::advanced", "win.mode");
    wait_log(&s.app.log, r#"Activate win.mode ["s:\"advanced\""] []"#);
    s.client.activate("g:win.zoom(int32 1)", "win.zoom");
    wait_log(&s.app.log, r#"Activate win.zoom ["i:1"] []"#);
    s.client.activate("g:win.sci(boolean true)", "win.sci");
    wait_log(&s.app.log, r#"Activate win.sci ["b:true"] []"#);

    // Refused: a target no item offered, the bare action (the id every
    // radio had before), and an offered id with another action.
    for (id, action) in [
        ("g:win.mode::hacker", "win.mode"),
        ("g:win.mode", "win.mode"),
        ("g:win.mode::basic", "win.zoom"),
        // The int32 radio's target as text (the id it had before RB-6).
        ("g:win.zoom::1", "win.zoom"),
        ("g:win.zoom(uint32 1)", "win.zoom"),
    ] {
        s.client.activate(id, action);
    }
    // Items without a target still activate without a parameter.
    s.client.activate("g:win.show-grid", "win.show-grid");
    wait_log(&s.app.log, "Activate win.show-grid [] []");
    s.client.activate("g:app.frob", "app.frob");
    wait_log(&s.app.log, "Activate app.frob [] []");

    assert_eq!(
        s.app.logged("Activate"),
        [
            r#"Activate win.mode ["s:\"advanced\""] []"#,
            r#"Activate win.zoom ["i:1"] []"#,
            r#"Activate win.sci ["b:true"] []"#,
            "Activate win.show-grid [] []",
            "Activate app.frob [] []",
        ]
    );
}

#[test]
fn targets_that_do_not_fit_the_action_are_shown_but_never_activated() {
    let s = setup("gt-misfit");
    let format = menu_with(&s, "Zoom Big");
    let misfits = ["Zoom Big", "Grid On", "Gone"];
    assert_eq!(field(&format, &misfits, "id"), ["g:win.zoom::big", "g:win.show-grid::on", "g:win.gone::x"]);
    // A radio whose state is of another type is never on; no state, no toggle.
    assert_eq!(states(&format, &misfits), [Some(false), Some(false), None]);
    // As GTK's menu tracker shows them (RB-6): a target not of the action's
    // parameter type, one on an action without a parameter, one on an
    // action the app does not export, and text for an int32 action.
    let shown_disabled = ["Zoom Big", "Grid On", "Gone", "Size Text 2"];
    assert_eq!(field(&format, &shown_disabled, "enabled"), [false, false, false, false]);
    // The typed radios beside them stay enabled.
    assert_eq!(field(&format, &TYPED, "enabled"), [true, true, true, true]);
    // A target snake cannot pass on: shown disabled, nothing to run.
    let pair = entry(&format, "Pair");
    assert_eq!((pair["enabled"].as_bool(), pair["id"].as_str()), (Some(false), Some("")), "{pair}");
    assert!(pair.get("action").is_none_or(|a| a == ""), "{pair}");
    // Disabled, yet still offered under its string id: activation itself
    // must refuse to coerce it.
    let text_2 = entry(&format, "Size Text 2")["id"].as_str().unwrap().to_string();
    assert_eq!(text_2, "g:win.size::2");

    for (id, action) in [
        ("g:win.zoom::big", "win.zoom"),
        ("g:win.show-grid::on", "win.show-grid"),
        ("g:win.gone::x", "win.gone"),
        ("g:win.pair", "win.pair"),
        ("", "win.pair"),
        // Offered with the menu, but its string target is never coerced
        // to the action's int32.
        (text_2.as_str(), "win.size"),
    ] {
        s.client.activate(id, action);
    }
    // Snake keeps serving, and refused all of them before calling the app.
    let zoom_1 = entry(&format, "Zoom 1")["id"].as_str().unwrap().to_string();
    s.client.activate(&zoom_1, "win.zoom");
    wait_log(&s.app.log, r#"Activate win.zoom ["i:1"] []"#);
    assert_eq!(s.app.logged("Activate"), [r#"Activate win.zoom ["i:1"] []"#]);
}
