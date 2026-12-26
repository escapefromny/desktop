//! S1-2: a slow app cannot hold up the bar. Its DescribeAll here blocks it
//! for 2 s per call (as a busy main loop does); snake waits at most 250 ms,
//! asks the app and window groups at once, and falls back to keystrokes.
//! No lock is held while snake waits, so other focus changes go on.
//! (The GMenu app's DescribeAll delay below does not block its other
//! calls; `busy_app.rs` covers apps whose whole connection is blocked.)

mod bus_support;
mod fake_app;

use std::time::{Duration, Instant};

use bus_support::*;
use fake_app::actions::*;
use fake_app::client::*;
use fake_app::*;

const SLOW_MS: u64 = 2000;
/// The bound the calls must return within: well under one slow
/// DescribeAll, let alone the two the app and window groups take.
const BOUND: Duration = Duration::from_millis(1000);
/// Under two 250 ms timeouts in a row.
const CONCURRENT: Duration = Duration::from_millis(450);
/// A focus change that waits for nothing takes a few ms.
const UNBLOCKED: Duration = Duration::from_millis(150);

fn exports() -> Vec<(&'static str, Action)> {
    vec![
        ("app.about", action(true, "", None)),
        ("app.new-window", action(true, "", None)),
        ("win.show-help-overlay", action(true, "", None)),
    ]
}

struct Setup {
    app: ActionsApp,
    bus: Bus,
    _snake: Snake,
}

fn setup(tag: &str) -> Setup {
    let bus = Bus::new(tag);
    let snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = ActionsApp::new(&bus.address, exports());
    Setup { app, bus, _snake: snake }
}

fn focus_app(client: &Client, app: &ActionsApp) -> serde_json::Value {
    let name = app.unique_name();
    client.focus(&Window {
        app_id: "org.example.Slow",
        window_id: 1,
        bus_name: &name,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    })
}

fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let out = f();
    (out, start.elapsed())
}

#[test]
fn focus_on_a_slow_app_returns_in_time_with_the_default_menus() {
    let s = setup("slow-focus");
    s.app.set_delay(SLOW_MS);
    let client = Client { conn: s.bus.connect() };
    let (reply, took) = timed(|| focus_app(&client, &s.app));
    assert!(took < BOUND, "FocusChanged took {took:?}");
    // One 250 ms wait for both groups, asked at once: two waits one after
    // the other would take 500 ms.
    assert!(took < CONCURRENT, "FocusChanged took {took:?}: the groups were asked one after the other");
    assert_eq!(top_ids(&reply), ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"]);
    // The standard items need the table snake gave up on: the defaults.
    let (app_menu, took) = timed(|| client.open("k:app"));
    assert!(took < BOUND, "OpenSubmenu took {took:?}");
    assert_eq!(labels(&app_menu), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
}

#[test]
fn opening_a_menu_while_the_app_is_slow_falls_back_to_keystrokes() {
    let s = setup("slow-open");
    let client = Client { conn: s.bus.connect() };
    focus_app(&client, &s.app);
    let fast = client.open("k:file");
    assert_eq!(entry(&fast, "New Window")["id"], "x:app.new-window");

    s.app.set_delay(SLOW_MS);
    let (file, took) = timed(|| client.open("k:file"));
    assert!(took < CONCURRENT, "OpenSubmenu took {took:?}");
    let new = entry(&file, "New Window");
    assert_eq!((new["id"].as_str(), new["accel"].as_str(), new["enabled"].as_bool()), (Some(""), Some("<Primary>n"), Some(true)));
    let (app_menu, took) = timed(|| client.open("k:app"));
    assert!(took < CONCURRENT, "OpenSubmenu took {took:?}");
    // About has no keystroke to fall back to: shown, disabled.
    let about = entry(&app_menu, "About");
    assert_eq!((about["id"].as_str(), about["enabled"].as_bool()), (Some(""), Some(false)));

    let (help, took) = timed(|| client.open("k:help"));
    assert!(took < BOUND, "OpenSubmenu took {took:?}");
    // Keyboard Shortcuts is run by the app's action only, never by a
    // keystroke (R2-2): with the action missing it is shown disabled.
    let shortcuts = entry(&help, "Keyboard Shortcuts");
    assert_eq!(
        (shortcuts["id"].as_str(), shortcuts.get("accel"), shortcuts["enabled"].as_bool()),
        (Some(""), None, Some(false))
    );
}

#[test]
fn a_slow_focus_does_not_hold_up_a_later_one_nor_overwrite_it() {
    let s = setup("slow-race");
    s.app.set_delay(SLOW_MS);
    let slow_client = Client { conn: s.bus.connect() };
    let client = Client { conn: s.bus.connect() };
    let name = s.app.unique_name();

    let slow = std::thread::spawn(move || {
        let (_, took) = timed(|| {
            slow_client.focus(&Window {
                app_id: "org.example.Slow",
                window_id: 1,
                bus_name: &name,
                app_actions_path: APP_PATH,
                win_actions_path: WIN_PATH,
                ..Window::default()
            })
        });
        (took, Instant::now())
    });
    // Once snake is waiting on the app, focus moves on.
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.app.logged("DescribeAll").is_empty() {
        assert!(Instant::now() < deadline, "snake never asked the app");
        std::thread::sleep(Duration::from_millis(5));
    }
    let (reply, took) = timed(|| client.focus(&Window { app_id: "org.example.Other", window_id: 2, ..Window::default() }));
    let other_done = Instant::now();
    assert_eq!(reply["app_name"], "Other");
    let (slow_took, slow_done) = slow.join().unwrap();
    assert!(slow_took < BOUND, "slow FocusChanged took {slow_took:?}");
    // It did not wait for the slow one at all (a few ms; waiting for the
    // slow one's timeout would take most of 250 ms).
    assert!(took < UNBLOCKED, "the later FocusChanged took {took:?}: it waited for the slow one");
    assert!(other_done < slow_done, "the later focus change finished after the slow one");

    // The slow app's context, finished last, did not replace the later one.
    let app_menu = client.open("k:app");
    let hide = app_menu.iter().find(|i| i["builtin"] == "hide-app").unwrap();
    assert_eq!(hide["label"], "Hide Other");
}

#[test]
fn a_gmenu_app_slow_to_describe_its_actions_still_opens_in_time() {
    let bus = Bus::new("slow-gmenu");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let menus = vec![(0, 0, vec![submenu("_Tools", 1, 0)]), (1, 0, vec![item("Frob", "app.frob"), item("Grid", "win.grid")])];
    let app = GMenuApp::new(&bus.address, menus, &[("app.frob", false, None), ("win.grid", true, Some(true))]);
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
    let tools = client.open("k:other:0");
    assert_eq!(entry(&tools, "Frob")["enabled"], false);
    assert_eq!(entry(&tools, "Grid")["toggle_state"], true);

    app.set_describe_delay(SLOW_MS);
    let (tools, took) = timed(|| client.open("k:other:0"));
    // The app, window and menubar groups were asked at once, each for at
    // most 250 ms.
    assert!(took < CONCURRENT, "OpenSubmenu took {took:?}");
    assert_eq!(app.log.lock().unwrap().iter().filter(|l| l.starts_with("DescribeAll")).count(), 2 + 2);
    // Without the states, the items show as an unreadable group always
    // made them: enabled, no toggle.
    assert_eq!(labels(&tools), ["Frob", "Grid"]);
    assert_eq!(entry(&tools, "Frob")["enabled"], true);
    assert!(entry(&tools, "Grid").get("toggle_state").is_none(), "{tools:?}");
}
