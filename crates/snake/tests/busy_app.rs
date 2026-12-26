//! S1-9: an app whose exported menu does not answer cannot hold up the
//! bar. Here the GMenu app's org.gtk.Menus.Start blocks the app's whole
//! connection (as a busy main loop does). Snake waits at most 250 ms for
//! any one call, then builds the frame from its baselines; only what it
//! sent can be activated (S1-1). Once the app answers again, its menus come
//! back, and every Start snake gave up on was ended (S1-12). The dbusmenu
//! side is in busy_dbusmenu.rs; the MenusChanged snake raises when the late
//! reply comes (S1-10) is in late_reply.rs.

mod bus_support;
mod fake_app;

use std::collections::BTreeMap;

use bus_support::*;
use fake_app::busy::*;
use fake_app::client::*;
use fake_app::*;

#[test]
fn a_gmenu_app_whose_start_blocks_gets_the_baseline_frame_in_time() {
    let bus = Bus::new("busy-gmenu");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let menus = vec![(0, 0, vec![submenu("_Tools", 1, 0)]), (1, 0, vec![item("Frob", "app.frob")])];
    let app = GMenuApp::new(&bus.address, menus, &[("app.frob", true, None)]);
    let c = Client { conn: bus.connect() };
    let name = app.unique_name();
    let window = Window {
        app_id: "org.example.Busy",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    };

    app.set_start_block(BUSY_MS);
    let (reply, took) = timed(|| c.focus(&window));
    assert!(took < BOUND, "FocusChanged took {took:?}");
    assert_eq!(top_ids(&reply), BARE);
    // Missing, not empty: the extension does not retry into the busy app.
    assert!(reply.get("source_empty").is_none(), "{reply}");

    for id in ["k:file", "k:window", "k:other:0"] {
        let (items, took) = timed(|| c.open(id));
        assert!(took < BOUND, "OpenSubmenu({id}) took {took:?}");
        assert!(!labels(&items).contains(&"Frob".to_string()), "{id}: {items:?}");
    }
    assert!(labels(&c.open("k:file")).contains(&"Close Window".to_string()));
    let (nested, took) = timed(|| c.open("g:1"));
    assert!(took < BOUND, "OpenSubmenu(g:1) took {took:?}");
    assert!(nested.is_empty(), "{nested:?}");
    // The app's own item was never sent, so it cannot run (S1-1).
    c.activate("g:app.frob", "app.frob");

    // Each Start snake gave up on is ended, naming the same groups, so a
    // late Start does not leave snake subscribed to the busy app (S1-12):
    // the focus's tree read, and the g:1 submenu read.
    // g:1 was the blocked phase's last call into the app, so once its End
    // is in, so is everything before it.
    app.set_start_block(0);
    wait_log(&app.log, "End [1]");
    wait_every_start_ended(&app.log);
    let log = app.log.lock().unwrap().clone();
    assert_eq!(log[..2], ["Start [0]", "End [0]"], "{log:?}");
    let g1 = log.iter().position(|l| l == "Start [1]").unwrap_or_else(|| panic!("{log:?}"));
    assert_eq!(log[g1 + 1], "End [1]", "{log:?}");
    for (i, line) in log.iter().enumerate().filter(|(_, l)| l.starts_with("Start")) {
        let end = line.replacen("Start", "End", 1);
        assert_eq!(log.get(i + 1), Some(&end), "a timed-out Start not ended at once: {log:?}");
    }

    // The app answers again: its menu is back, and what is sent runs.
    let reply = focus_until_answered(&c, &window);
    assert_eq!(top_labels(&reply)[4], "Tools");
    let tools = c.open("k:other:0");
    assert_eq!(entry(&tools, "Frob")["id"], "g:app.frob");
    c.activate("g:app.frob", "app.frob");
    wait_log(&app.log, "Activate app.frob");
    assert_eq!(logged(&app.log, "Activate"), ["Activate app.frob"]);
    wait_every_start_ended(&app.log);
}

#[test]
fn start_end_counts_counts_each_group_of_each_line() {
    let log: Vec<String> =
        ["Start [0]", "End [0]", "Start [1, 2]", "End [0, 1, 2]", "DescribeAll app", "Start [3]"]
            .map(String::from)
            .to_vec();
    let counts = start_end_counts(&log);
    assert_eq!(counts, BTreeMap::from([(0, (1, 2)), (1, (1, 1)), (2, (1, 1)), (3, (1, 0))]));
}
