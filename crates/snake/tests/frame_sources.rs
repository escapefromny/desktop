//! The frame end to end for the other sources of today: a dbusmenu app
//! registered with the Registrar, a curated config, and the built-in
//! defaults, with the homepage from a fixture metainfo directory.

mod bus_support;
mod fake_app;

use std::time::Duration;

use bus_support::*;
use fake_app::client::*;
use fake_app::*;

const BARE: [&str; 6] = ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"];

fn tree() -> Node {
    node(0, "", &[], vec![
        node(1, "_File", &[], vec![node(10, "_Save", &["Control", "s"], vec![]), node(11, "_Quit", &["Control", "q"], vec![])]),
        node(2, "_Edit", &[], vec![node(20, "_Copy", &["Control", "c"], vec![]), node(21, "Paste", &[], vec![])]),
        node(3, "_Werkzeuge", &[], vec![node(30, "Frob", &[], vec![]), node(31, "Mehr", &[], vec![node(310, "Tief", &[], vec![])])]),
    ])
}

fn client(bus: &Bus) -> Client {
    Client { conn: bus.connect() }
}

#[test]
fn a_dbusmenu_app_fills_the_frame_and_activates_by_d_ids() {
    let bus = Bus::new("dm");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let app = DbusmenuApp::new(&bus.address, tree());
    app.register(77);
    let c = client(&bus);
    let changed = c.menus_changed();

    let reply = c.focus(&Window { app_id: "org.example.Dbus", window_id: 77, ..Window::default() });
    assert_eq!(reply["app_name"], "Dbus");
    assert_eq!(top_ids(&reply), ["k:app", "k:file", "k:edit", "k:view", "k:other:0", "k:window", "k:help"]);
    assert_eq!(top_labels(&reply)[4], "Werkzeuge");
    // Focus primes the lazily built submenus, as before K1.
    let primed = app.log.lock().unwrap().iter().filter(|l| l.starts_with("AboutToShow")).count();
    assert!(primed >= 4, "{:?}", app.log.lock().unwrap());

    // A dbusmenu app is not known to use the GTK keystroke convention
    // (R2-2): its own items and accelerators, and the shell's Close Window
    // instead of a Ctrl+W guess.
    let file = c.open("k:file");
    assert_eq!(labels(&file), ["Save", "—", "[close-window]"]);
    assert_eq!(file[2]["label"], "Close Window");
    assert!(file[2].get("accel").is_none(), "{file:?}");
    assert_eq!(entry(&file, "Save")["id"], "d:10");
    assert_eq!(entry(&file, "Save")["accel"], "Ctrl+s");
    let edit = c.open("k:edit");
    // Only the app's own Edit items: no keystroke baselines, and no
    // keystroke fallback on its items.
    assert_eq!(labels(&edit), ["Copy", "Paste"]);
    assert_eq!((edit[0]["id"].as_str(), edit[1]["id"].as_str()), (Some("d:20"), Some("d:21")));
    let app_menu = c.open("k:app");
    // The app's Quit merges into the builtin Quit (R3-3).
    assert_eq!(entry(&app_menu, "Quit")["builtin"], "quit-app");
    assert!(!format!("{app_menu:?}").contains("d:11"));
    let tools = c.open("k:other:0");
    assert_eq!(labels(&tools), ["Frob", "Mehr"]);
    let nested = entry(&tools, "Mehr");
    assert_eq!(nested["submenu_id"], "d:31");
    assert_eq!(nested["children"][0]["id"], "d:310");
    assert_eq!(labels(&c.open("d:31")), ["Tief"]);

    // Opening a frame menu reads the tree without priming it again, so
    // apps that rebuild on AboutToShow do not rebuild under an open menu.
    // (The nested d:31 above primes only itself, as before.)
    let after: Vec<_> = app.log.lock().unwrap().iter().filter(|l| l.starts_with("AboutToShow")).cloned().collect();
    assert_eq!(after.len(), primed + 1, "{after:?}");
    assert_eq!(after.last().unwrap(), "AboutToShow 31");

    c.activate("d:20", "20");
    wait_log(&app.log, "Event 20 clicked");
    c.activate("g:app.save", "app.save");
    c.activate("d:21", "21");
    // Offered inline as a prefetched child of Mehr, and by d:31.
    c.activate("d:310", "310");
    wait_log(&app.log, "Event 310 clicked");
    wait_log(&app.log, "Event 21 clicked");
    let events: Vec<_> = app.log.lock().unwrap().iter().filter(|l| l.ends_with("clicked")).cloned().collect();
    assert_eq!(events, ["Event 20 clicked", "Event 21 clicked", "Event 310 clicked"]);

    // Layout changes still raise MenusChanged.
    let mut seen = false;
    for _ in 0..50 {
        app.emit_layout_updated();
        if changed.recv_timeout(Duration::from_millis(100)).is_ok() {
            seen = true;
            break;
        }
    }
    assert!(seen, "no MenusChanged after LayoutUpdated");
}

/// A registered app with no menus yet is as one that exported nothing
/// (gtk4-inject-r3 G2): no retries are asked (RB3-1); its layout watch
/// refreshes the bar once it fills (empty_export.rs, empty_export_watch.rs).
#[test]
fn a_registered_app_with_no_menus_yet_is_as_one_with_no_export() {
    let bus = Bus::new("dm-empty");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let app = DbusmenuApp::new(&bus.address, node(0, "", &[], vec![]));
    app.register(5);
    let reply = client(&bus).focus(&Window { app_id: "org.example.Late", window_id: 5, ..Window::default() });
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert_eq!(top_ids(&reply), BARE);
}

#[test]
fn a_curated_config_fills_the_frame_with_the_homepage_from_metainfo() {
    let bus = Bus::new("curated");
    let menus = bus.home().join(".config/escapefromny/menus");
    std::fs::create_dir_all(&menus).unwrap();
    std::fs::write(
        menus.join("org.example.Curated.json"),
        r#"{"defaults": {
            "File": [{"label": "Export", "accel": "<Primary>e"}, "---", {"label": "Close", "accel": "<Primary>w"}],
            "Tools": [{"label": "Docs", "url": "https://example.org/docs"}, {"label": "Run", "exec": "true"}]
        }}"#,
    )
    .unwrap();
    let share = bus.home().join("share");
    std::fs::create_dir_all(share.join("metainfo")).unwrap();
    std::fs::write(
        share.join("metainfo/org.example.Curated.metainfo.xml"),
        r#"<component><url type="homepage">https://example.org/</url></component>"#,
    )
    .unwrap();
    let _snake = bus.snake_with(&[("XDG_DATA_DIRS", share.to_str().unwrap())]);
    bus.wait_owned(SNAKE);
    let c = client(&bus);

    let reply = c.focus(&Window { app_id: "org.example.Curated", ..Window::default() });
    assert_eq!(top_labels(&reply), ["Curated", "File", "Edit", "View", "Tools", "Window", "Help"]);
    let file = c.open("k:file");
    assert_eq!(labels(&file), ["Export", "—", "Close"]);
    assert_eq!(entry(&file, "Export")["accel"], "<Primary>e");
    let tools = c.open("k:other:0");
    assert_eq!(entry(&tools, "Docs")["url"], "https://example.org/docs");
    assert_eq!(entry(&tools, "Run")["exec"], "true");
    let help = c.open("k:help");
    assert_eq!(labels(&help), ["Help", "Homepage"], "Keyboard Shortcuts: no frame item (R2-2)");
    assert_eq!(entry(&help, "Homepage")["url"], "https://example.org/");
}

/// Warp-like (R2-2, B1-4): no bus name, no AT-SPI, step 5 with nothing
/// exported. Snake knows nothing of the app, so it guesses no keystroke:
/// no default menus, no keystroke baselines, the shell's Close Window,
/// and a placeholder row where a menu is left empty.
#[test]
fn an_app_snake_knows_nothing_about_gets_no_keystroke_guesses() {
    let bus = Bus::new("defaults");
    let _snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let c = client(&bus);
    let reply = c.focus(&Window { app_id: "org.example.Nothing", ..Window::default() });
    assert_eq!(top_ids(&reply), BARE);
    assert!(reply.get("source_empty").is_none());
    let file = c.open("k:file");
    assert_eq!(labels(&file), ["[close-window]"]);
    let edit = c.open("k:edit");
    assert_eq!(labels(&edit), ["No Items"]);
    assert_eq!((edit[0]["enabled"].as_bool(), edit[0]["id"].as_str()), (Some(false), Some("")));
    assert!(edit[0].get("accel").is_none(), "{edit:?}");
    assert_eq!(labels(&c.open("k:view")), ["[fullscreen]"]);
    assert_eq!(labels(&c.open("k:window")), ["[window-management]"]);
    assert_eq!(labels(&c.open("k:help")), ["No Items"]);
    assert_eq!(labels(&c.open("k:app")), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    // Nothing anywhere carries a keystroke to send.
    for key in BARE {
        let json = serde_json::to_string(&c.open(key)).unwrap();
        assert!(!json.contains("accel"), "{key}: {json}");
    }
    // Anything daemon-side is refused without a source.
    c.activate("g:app.quit", "app.quit");
    c.activate("d:1", "1");
    assert_eq!(top_ids(&c.focus(&Window { app_id: "org.example.Nothing", ..Window::default() })), BARE);
}
