//! Exported GTK actions end to end (S1), with a real snake and fake apps on
//! a private bus: an app that exports org.gtk.Actions but no menu gets the
//! standard app menu in the frame, from an allowlist only; its items show
//! live enabled and toggle state when a menu opens; and ActivateItem("x:")
//! reaches the app's Activate for the items the menus offered, and only
//! those.

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::actions::*;
use fake_app::client::*;
use fake_app::*;
use serde_json::Value as Json;

const BARE: [&str; 6] = ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"];

fn app_actions() -> Vec<(&'static str, Action)> {
    vec![
        ("app.about", action(true, "", None)),
        ("app.quit", action(true, "", None)),
        // What F1 apps export besides their menus: never shown.
        ("app.kill", action(true, "", None)),
        ("app.power-off", action(true, "", None)),
        ("win.format-disk", action(true, "", None)),
        ("win.show-help-overlay", action(true, "", None)),
        ("win.undo", action(false, "", None)),
        ("win.fullscreen", action(true, "", Some(ov(true)))),
        ("win.mode", action(true, "s", Some(ov("dark")))),
        ("win.zoom", action(true, "i", Some(ov(1i32)))),
    ]
}

struct Setup {
    app: ActionsApp,
    client: Client,
    _snake: Snake,
    bus: Bus,
}

fn setup(tag: &str) -> Setup {
    let bus = Bus::new(tag);
    let snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = ActionsApp::new(&bus.address, app_actions());
    let client = Client { conn: bus.connect() };
    Setup { app, client, _snake: snake, bus }
}

fn focus(s: &Setup, app_id: &str) -> Json {
    let name = s.app.unique_name();
    s.client.focus(&Window {
        app_id,
        bus_name: &name,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    })
}

fn toggle(item: &Json) -> (Option<&str>, Option<bool>) {
    (item["toggle_type"].as_str(), item["toggle_state"].as_bool())
}

#[test]
fn an_app_with_actions_and_no_menu_gets_the_standard_items_in_the_frame() {
    let s = setup("xa-focus");
    let reply = focus(&s, "org.example.Actions");
    assert_eq!(reply["app_name"], "Actions");
    assert_eq!(top_ids(&reply), BARE);
    assert!(reply.get("source_empty").is_none(), "{reply}");

    let app = s.client.open("k:app");
    assert_eq!(labels(&app), ["About", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    let about = entry(&app, "About");
    assert_eq!((about["id"].as_str(), about["action"].as_str(), about["enabled"].as_bool()), (Some("x:app.about"), Some("app.about"), Some(true)));
    // Quit is the shell's builtin; the exported app.quit merges into it
    // and is offered nowhere (R3-3).
    let quit = app.last().unwrap();
    assert_eq!((quit["type"].as_str(), quit["builtin"].as_str(), quit["label"].as_str()), (Some("builtin"), Some("quit-app"), Some("Quit")));
    assert!(!format!("{app:?}").contains("app.quit"), "{app:?}");

    let help = s.client.open("k:help");
    assert_eq!(labels(&help), ["Keyboard Shortcuts", "Help"]);
    assert_eq!(entry(&help, "Keyboard Shortcuts")["id"], "x:win.show-help-overlay");
    // No help action: the baseline keystroke.
    let f1 = entry(&help, "Help");
    assert_eq!((f1["id"].as_str(), f1["accel"].as_str()), (Some(""), Some("F1")));

    // The disabled Undo takes the baseline's place, greyed; Redo is the
    // baseline keystroke; the default Edit items follow.
    let edit = s.client.open("k:edit");
    assert_eq!(labels(&edit), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Find"]);
    let undo = entry(&edit, "Undo");
    assert_eq!((undo["id"].as_str(), undo["enabled"].as_bool()), (Some("x:win.undo"), Some(false)));
    assert_eq!(entry(&edit, "Redo")["id"], "");

    let view = s.client.open("k:view");
    assert_eq!(labels(&view), ["Zoom In", "Zoom Out", "Reset Zoom", "—", "Fullscreen"]);
    let fs = entry(&view, "Fullscreen");
    assert_eq!(fs["id"], "x:win.fullscreen");
    assert_eq!(toggle(fs), (Some("checkmark"), Some(true)));

    // The default File menu, its Close in the baseline's place.
    assert_eq!(labels(&s.client.open("k:file")), ["New", "Open", "—", "Save", "Save As", "—", "Close"]);
    assert_eq!(labels(&s.client.open("k:window")), ["[window-management]"]);

    // Nothing the name table does not allow, anywhere.
    let mut all = reply.to_string();
    for key in BARE {
        all += &serde_json::to_string(&s.client.open(key)).unwrap();
    }
    for bad in ["kill", "power-off", "format-disk", "win.mode", "win.zoom"] {
        assert!(!all.contains(bad), "{bad} in {all}");
    }
}

#[test]
fn open_reflects_the_apps_state_as_it_is_now() {
    let s = setup("xa-live");
    focus(&s, "org.example.Actions");
    let before = s.app.logged("DescribeAll").len();
    assert!(before >= 2, "focus reads the name table: {:?}", s.app.log.lock().unwrap());

    s.app.set_enabled("win.undo", true);
    s.app.set_state("win.fullscreen", ov(false));
    let edit = s.client.open("k:edit");
    assert_eq!(entry(&edit, "Undo")["enabled"], true);
    assert_eq!(toggle(entry(&s.client.open("k:view"), "Fullscreen")), (Some("checkmark"), Some(false)));

    s.app.set_enabled("win.undo", false);
    s.app.set_state("win.fullscreen", ov(true));
    assert_eq!(entry(&s.client.open("k:edit"), "Undo")["enabled"], false);
    assert_eq!(toggle(entry(&s.client.open("k:view"), "Fullscreen")), (Some("checkmark"), Some(true)));

    // One DescribeAll per group per open of a menu with exported items;
    // none for a menu without.
    let after = s.app.logged("DescribeAll").len();
    assert_eq!(after - before, 4 * 2, "{:?}", s.app.log.lock().unwrap());
    s.client.open("k:window");
    s.client.open("k:file");
    assert_eq!(s.app.logged("DescribeAll").len(), after);
}

#[test]
fn offered_x_items_reach_the_apps_activate() {
    let s = setup("xa-activate");
    focus(&s, "org.example.Actions");
    for key in BARE {
        s.client.open(key);
    }

    s.client.activate("x:app.about", "app.about");
    wait_log(&s.app.log, r#"Activate app.about [] []"#);
    s.client.activate("x:win.fullscreen", "win.fullscreen");
    wait_log(&s.app.log, r#"Activate win.fullscreen [] []"#);
    s.client.activate("x:win.show-help-overlay", "win.show-help-overlay");
    wait_log(&s.app.log, r#"Activate win.show-help-overlay [] []"#);

    // Refused without a call: the offered Undo, which is disabled; actions
    // the app exports but no menu shows (with or without a target, the
    // parameterised ones included); not exported; malformed. Typed targets
    // are covered by the unit tests of `plan` until curated items (M1)
    // offer one.
    for (id, action) in [
        ("x:win.undo", "win.undo"), ("x:win.mode::light", "win.mode"), ("x:win.zoom::3", "win.zoom"),
        ("x:app.kill", "app.kill"), ("x:app.nope", "app.nope"), ("x:app.about::now", "app.about"),
        ("x:page.save", "page.save"), ("x:quit", "quit"), ("x:", ""),
        // The app's quit action: merged into the builtin Quit, never
        // offered (R3-3).
        ("x:app.quit", "app.quit"),
    ] {
        s.client.activate(id, action);
    }
    // An offered item after them: its call is logged after anything the
    // refused ones could have caused.
    s.client.activate("x:app.about", "app.about");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while s.app.logged("Activate").len() < 4 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(s.app.logged("Activate"), [
        r#"Activate app.about [] []"#,
        r#"Activate win.fullscreen [] []"#,
        r#"Activate win.show-help-overlay [] []"#,
        r#"Activate app.about [] []"#,
    ]);
}

#[test]
fn x_items_follow_focus_and_need_exported_groups() {
    let s = setup("xa-focus-moves");
    // Focus moves to a window with no bus name: nothing to call.
    s.client.focus(&Window { app_id: "org.example.Nothing", ..Window::default() });
    s.client.activate("x:app.about", "app.about");
    focus(&s, "org.example.Actions");
    s.client.open("k:app");
    s.client.activate("x:app.about", "app.about");
    wait_log(&s.app.log, "Activate app.about [] []");
    assert_eq!(s.app.logged("Activate"), ["Activate app.about [] []"]);
    // Without exported groups or AT-SPI, step 5 knows nothing of the app:
    // no default menus, no keystroke baselines (R2-2).
    let reply = s.client.focus(&Window { app_id: "org.example.Nothing", ..Window::default() });
    assert_eq!(top_ids(&reply), BARE);
    assert_eq!(labels(&s.client.open("k:app")), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!(labels(&s.client.open("k:help")), ["No Items"]);
    assert_eq!(labels(&s.client.open("k:file")), ["[close-window]"]);
    drop(s.bus);
}

#[test]
fn a_curated_menu_wins_over_the_standard_app_menu() {
    let bus = Bus::new("xa-curated");
    let menus = bus.home().join(".config/escapefromny/menus");
    std::fs::create_dir_all(&menus).unwrap();
    std::fs::write(menus.join("org.example.Actions.json"), r#"{"defaults": {"File": [{"label": "Export", "accel": "<Primary>e"}]}}"#).unwrap();
    let snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = ActionsApp::new(&bus.address, app_actions());
    let s = Setup { app, client: Client { conn: bus.connect() }, _snake: snake, bus };
    focus(&s, "org.example.Actions");
    assert_eq!(labels(&s.client.open("k:app")), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!(labels(&s.client.open("k:file")), ["Export", "—", "Close Window"]);
    // The curated menu names no actions, so no menu needs the table.
    assert!(s.app.logged("DescribeAll").is_empty(), "{:?}", s.app.log.lock().unwrap());
    // Nor does it offer any x: item, so none runs, though the app exports
    // them. (The call returns after snake has routed it.)
    s.client.activate("x:app.about", "app.about");
    s.client.activate("x:app.quit", "app.quit");
    assert!(s.app.logged("Activate").is_empty(), "{:?}", s.app.log.lock().unwrap());
}

#[test]
fn an_app_with_an_exported_menu_runs_its_menu_items_and_no_x_ids() {
    let bus = Bus::new("xa-gmenu");
    let _snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let menus = vec![(0, 0, vec![submenu("_Tools", 1, 0)]), (1, 0, vec![item("Frob", "app.frob")])];
    let app = GMenuApp::new(&bus.address, menus, &[("app.frob", true, None), ("win.find", true, None)]);
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();
    client.focus(&Window {
        app_id: "org.example.Fake",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    });
    // The exported menu wins: no standard items, so no x: id is offered.
    assert_eq!(labels(&client.open("k:app")), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!(labels(&client.open("k:other:0")), ["Frob"]);
    client.activate("x:win.find", "win.find");
    client.activate("x:app.frob", "app.frob");
    client.activate("g:app.frob", "app.frob");
    wait_log(&app.log, "Activate app.frob");
    let activations: Vec<_> = app.log.lock().unwrap().iter().filter(|l| l.starts_with("Activate")).cloned().collect();
    assert_eq!(activations, ["Activate app.frob"]);
}
