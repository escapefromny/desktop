//! Help's (Yelp's) primary menu as the gtk4-menus module exports it
//! (gtk4-inject-r4 H), end to end: a real snake and a fake app on a
//! private bus. The module marks the top-level item built from the
//! primary menu `x-efny-role` = `app` and labels it with the app's title
//! ("Help"). That menu is the app's whole menu folded into one button,
//! so only its app-level items go to AppName (About Help, by dedupe); its
//! other sections are placed by vote as the harvest of the same menu
//! places them: [New Window, Find in Page…, Print…] in File,
//! [Previous Page, Next Page] and [All Help] in View. Actions and
//! sections are Yelp 49's (`yelp-window.ui`; its zoom-controls section
//! holds a custom widget only, which the module does not copy).

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::busy::BARE;
use fake_app::client::*;
use fake_app::*;
use serde_json::Value as Json;

const SOURCE: &str = "gtk4-menus 0.1.0";

fn marked(mut e: Entry, role: &str) -> Entry {
    e.insert("x-efny-source".into(), ov(SOURCE));
    e.insert("x-efny-role".into(), ov(role));
    e
}

fn yelp() -> Vec<Menu> {
    vec![
        (0, 0, vec![section(0, 1)]),
        (0, 1, vec![marked(submenu("Help", 1, 0), "app")]),
        (1, 0, vec![section(1, 1), section(1, 2), section(1, 3), section(1, 4)]),
        (
            1,
            1,
            vec![
                item("New Window", "win.yelp-window-new"),
                item("Find in Page…", "win.yelp-window-find"),
                item("Print…", "win.yelp-view-print"),
            ],
        ),
        (1, 2, vec![item("Previous Page", "win.yelp-view-go-previous"), item("Next Page", "win.yelp-view-go-next")]),
        (1, 3, vec![item("All Help", "win.yelp-window-go-all")]),
        (1, 4, vec![item("About Help", "win.yelp-show-about-dialog")]),
    ]
}

const ACTIONS: &[(&str, bool, Option<bool>)] = &[
    ("win.yelp-window-new", true, None),
    ("win.yelp-window-find", true, None),
    ("win.yelp-view-print", true, None),
    ("win.yelp-view-go-previous", true, None),
    ("win.yelp-view-go-next", true, None),
    ("win.yelp-window-go-all", true, None),
    ("win.yelp-show-about-dialog", true, None),
];

#[test]
fn yelps_marked_primary_menu_is_placed_section_by_section() {
    let bus = Bus::new("gm-primary-yelp");
    let _snake = bus.snake_logged(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = GMenuApp::new(&bus.address, yelp(), ACTIONS);
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();
    let focus = client.focus(&Window {
        app_id: "org.gnome.Yelp",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    });
    assert_eq!(top_ids(&focus), BARE);

    let app_menu = client.open("k:app");
    let own: Vec<String> = labels(&app_menu).into_iter().take_while(|l| l != "[hide-app]").filter(|l| l != "—").collect();
    assert_eq!(own, ["About Help"]);
    assert_eq!(entry(&app_menu, "About Help")["id"], "g:win.yelp-show-about-dialog");

    let file = client.open("k:file");
    assert_eq!(labels(&file), ["New Window", "Find in Page…", "Print…", "—", "Close Window"]);
    assert_eq!(entry(&file, "Print…")["id"], "g:win.yelp-view-print");
    let view = client.open("k:view");
    assert_eq!(labels(&view)[..4], ["Previous Page", "Next Page", "—", "All Help"]);

    // Each item once.
    let all: Vec<Json> = top_ids(&focus).iter().flat_map(|k| client.open(k)).collect();
    for (action, _, _) in ACTIONS {
        let id = format!("g:{action}");
        assert_eq!(all.iter().filter(|i| i["id"] == id.as_str()).count(), 1, "{id}: {:?}", labels(&all));
    }
}
