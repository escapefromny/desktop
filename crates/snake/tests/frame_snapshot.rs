//! K1-5: a frame menu opened while focus changes is built from one
//! snapshot: the new app's source with the new app's name and menus, or
//! the old app's with the old's, never a mix.

mod bus_support;
mod fake_app;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use bus_support::*;
use fake_app::client::*;
use fake_app::*;

#[test]
fn frame_menus_opened_during_focus_changes_never_mix_two_apps() {
    let bus = Bus::new("snapshot");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let menus = vec![
        (0, 0, vec![section(0, 1)]),
        (0, 1, vec![submenu("_File", 1, 0)]),
        (1, 0, vec![item("_Save", "app.save"), item("_About Fake", "app.about")]),
    ];
    let app = GMenuApp::new(&bus.address, menus, &[("app.save", true, None), ("app.about", true, None)]);
    let name = app.unique_name();
    let focuser = Client { conn: bus.connect() };
    let opener = Client { conn: bus.connect() };

    let done = Arc::new(AtomicBool::new(false));
    let reader = {
        let done = done.clone();
        std::thread::spawn(move || {
            let mut seen = (0, 0);
            while !done.load(Ordering::SeqCst) {
                let items = opener.open("k:app");
                if items.is_empty() {
                    continue;
                }
                let hide = items.iter().find(|i| i["builtin"] == "hide-app").expect("hide-app");
                let hide = hide["label"].as_str().unwrap().to_string();
                // Fake's About lands first in AppName; Other has none. (Its
                // Quit would not tell them apart: Quit is always the
                // builtin, R3-3.)
                let first = &items[0];
                let gmenu_about = first["id"] == "g:app.about";
                assert_eq!(hide == "Hide Fake", gmenu_about, "mixed frame: {hide:?} with first item {first}");
                if gmenu_about { seen.0 += 1 } else { seen.1 += 1 }
            }
            seen
        })
    };
    for _ in 0..150 {
        focuser.focus(&Window {
            app_id: "org.example.Fake",
            bus_name: &name,
            menubar_path: MENUBAR,
            app_actions_path: APP_PATH,
            win_actions_path: WIN_PATH,
            ..Window::default()
        });
        focuser.focus(&Window { app_id: "org.example.Other", window_id: 5, ..Window::default() });
    }
    done.store(true, Ordering::SeqCst);
    let (fake, other) = reader.join().expect("reader thread");
    // Both apps' menus were actually read while focus moved.
    assert!(fake > 0 && other > 0, "fake {fake}, other {other}");
}
