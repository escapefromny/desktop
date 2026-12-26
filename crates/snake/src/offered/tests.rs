//! The offered set: which pairs run, for which generations, and when a
//! new focus clears them.

use super::{Offered, LINEAGE_CAP};
use crate::actions::ActionPaths;
use crate::model::MenuItem;
use crate::state::{FrameContext, MenuSource};

fn leaf(id: &str, action: &str) -> MenuItem {
    MenuItem { id: id.into(), action: action.into(), item_type: "item".into(), ..MenuItem::default() }
}

fn submenu(id: &str, children: Vec<MenuItem>) -> MenuItem {
    MenuItem { id: id.into(), submenu_id: id.into(), item_type: "submenu".into(), children, ..MenuItem::default() }
}

#[test]
fn only_recorded_pairs_of_the_current_generation_are_allowed() {
    let mut o = Offered::default();
    o.reset(1);
    o.record(1, &[leaf("x:app.about", "app.about"), leaf("g:app.save", "app.save"), leaf("d:7", "7")]);
    assert!(o.allows(1, "x:app.about", "app.about"));
    assert!(o.allows(1, "g:app.save", "app.save"));
    assert!(o.allows(1, "d:7", "7"));
    // Forged: never offered, or an offered id with another action.
    assert!(!o.allows(1, "x:app.kill", "app.kill"));
    assert!(!o.allows(1, "g:app.save", "app.kill"));
    assert!(!o.allows(1, "x:app.about", ""));
    // Another generation.
    assert!(!o.allows(0, "x:app.about", "app.about"));
    assert!(!o.allows(2, "x:app.about", "app.about"));
}

#[test]
fn a_new_focus_clears_what_the_old_one_offered() {
    let mut o = Offered::default();
    o.reset(1);
    o.record(1, &[leaf("x:app.quit", "app.quit")]);
    assert!(o.is_current(1) && !o.is_current(2));
    o.reset(2);
    assert!(o.is_current(2) && !o.is_current(1));
    assert!(!o.allows(2, "x:app.quit", "app.quit"));
    assert!(!o.allows(1, "x:app.quit", "app.quit"));
    o.record(2, &[leaf("x:app.quit", "app.quit")]);
    assert!(o.allows(2, "x:app.quit", "app.quit"));
}

#[test]
fn a_reply_built_for_an_old_focus_offers_nothing() {
    let mut o = Offered::default();
    o.reset(3);
    o.record(2, &[leaf("x:app.quit", "app.quit")]);
    assert!(!o.allows(3, "x:app.quit", "app.quit"));
    assert!(!o.allows(2, "x:app.quit", "app.quit"));
}

#[test]
fn prefetched_children_are_offered_and_menus_themselves_are_not() {
    let mut o = Offered::default();
    o.reset(1);
    let deep = submenu("d:30", vec![leaf("d:31", "31"), submenu("d:32", vec![leaf("d:33", "33")])]);
    o.record(1, &[deep]);
    assert!(o.allows(1, "d:31", "31"));
    assert!(o.allows(1, "d:33", "33"));
    assert!(!o.allows(1, "d:30", ""));
    assert!(!o.allows(1, "d:32", ""));
}

#[test]
fn items_the_shell_runs_are_not_offered() {
    let mut o = Offered::default();
    o.reset(1);
    let keys = MenuItem { label: "Copy".into(), accel: "<Primary>c".into(), item_type: "item".into(), ..MenuItem::default() };
    let sep = MenuItem { id: "s".into(), action: "s".into(), item_type: "separator".into(), ..MenuItem::default() };
    let builtin = MenuItem { id: "b".into(), action: "b".into(), item_type: "builtin".into(), ..MenuItem::default() };
    let no_action = leaf("x:app.about", "");
    o.record(1, &[keys, sep, builtin, no_action]);
    for (id, action) in [("", ""), ("s", "s"), ("b", "b"), ("x:app.about", "")] {
        assert!(!o.allows(1, id, action), "{id} {action}");
    }
}

#[test]
fn advance_keeps_what_was_offered_under_the_new_generation() {
    let mut o = Offered::default();
    o.reset(1);
    o.record(1, &[leaf("d:30", "30")]);
    o.advance(2);
    assert!(o.allows(2, "d:30", "30"));
    assert!(o.allows(1, "d:30", "30"), "a click snapshotted before the refresh (S1-16)");
    // A reply still being built for the refreshed generation (S1-16).
    o.record(1, &[leaf("d:31", "31")]);
    assert!(o.allows(2, "d:31", "31"));
    o.reset(3);
    o.record(1, &[leaf("d:34", "34")]);
    o.record(2, &[leaf("d:35", "35")]);
    assert!(!o.allows(3, "d:30", "30") && !o.allows(3, "d:34", "34") && !o.allows(3, "d:35", "35"));
    assert!(!o.allows(1, "d:31", "31") && !o.allows(2, "d:31", "31"));
    o.record(3, &[leaf("d:32", "32")]);
    assert!(o.allows(3, "d:32", "32") && !o.allows(3, "d:33", "33"));
}

fn ctx(generation: u64, window_id: u32, bus: &str, actions_bus: &str) -> FrameContext {
    FrameContext {
        generation,
        window_id,
        source: MenuSource::GMenuModel {
            bus_name: bus.into(),
            menubar_path: "/m".into(),
            app_actions_path: "/a".into(),
            win_actions_path: "/w".into(),
        },
        actions: ActionPaths::from_focus(actions_bus, "/a", "/w"),
        ..FrameContext::default()
    }
}

/// Whether `next` kept the pairs offered under `previous`.
fn kept(previous: &FrameContext, next: &FrameContext) -> bool {
    let mut o = Offered::default();
    o.reset(previous.generation);
    o.record(previous.generation, &[leaf("g:app.quit", "app.quit")]);
    o.refocus(previous, next);
    // Either way the new focus is current from now on, and the
    // previous one still is only if the new one refreshed it.
    assert!(o.is_current(next.generation));
    let kept = o.allows(next.generation, "g:app.quit", "app.quit");
    assert_eq!(o.is_current(previous.generation), kept);
    kept
}

#[test]
fn only_the_same_window_and_source_is_a_refresh() {
    let was = ctx(4, 7, ":1.5", ":1.5");
    assert!(kept(&was, &ctx(5, 7, ":1.5", ":1.5")));
    // Another window, another app on the window (a restart), other
    // action groups.
    assert!(!kept(&was, &ctx(5, 8, ":1.5", ":1.5")));
    assert!(!kept(&was, &ctx(5, 7, ":1.9", ":1.5")));
    assert!(!kept(&was, &ctx(5, 7, ":1.5", ":1.9")));
    // Window id 0 (the extension's fallback) is no window: two of them
    // are never one window.
    assert!(!kept(&ctx(4, 0, ":1.5", ":1.5"), &ctx(5, 0, ":1.5", ":1.5")));
    let no_bus = |generation, window_id| FrameContext { generation, window_id, ..FrameContext::default() };
    assert!(!kept(&no_bus(4, 0), &no_bus(5, 0)));
    assert!(kept(&no_bus(4, 9), &no_bus(5, 9)), "a no-bus window is identified by its id");
    let mut other_path = ctx(5, 7, ":1.5", ":1.5");
    other_path.source = MenuSource::GMenuModel {
        bus_name: ":1.5".into(),
        menubar_path: "/other".into(),
        app_actions_path: "/a".into(),
        win_actions_path: "/w".into(),
    };
    assert!(!kept(&was, &other_path));
    let mut no_actions = ctx(5, 7, ":1.5", ":1.5");
    no_actions.actions = None;
    assert!(!kept(&was, &no_actions));
    let dbusmenu = |sender: &str| MenuSource::Dbusmenu {
        sender: sender.into(),
        object_path: "/MenuBar/1".try_into().unwrap(),
    };
    let mut d = ctx(4, 7, ":1.5", "");
    d.source = dbusmenu(":1.5");
    let mut same = ctx(5, 7, ":1.5", "");
    same.source = dbusmenu(":1.5");
    assert!(kept(&d, &same));
    let mut restarted = ctx(5, 7, ":1.5", "");
    restarted.source = dbusmenu(":1.6");
    assert!(!kept(&d, &restarted));
    assert!(!kept(&d, &ctx(5, 7, ":1.5", "")), "dbusmenu to GMenuModel");
}

#[test]
fn the_first_focus_is_not_a_refresh_of_the_empty_context() {
    let mut o = Offered::default();
    o.record(0, &[leaf("d:1", "1")]);
    o.refocus(&FrameContext::default(), &FrameContext { generation: 1, ..FrameContext::default() });
    assert!(!o.allows(1, "d:1", "1"));
}

#[test]
fn the_lineage_keeps_the_last_installed_generations_only() {
    assert_eq!(LINEAGE_CAP, 8);
    let mut o = Offered::default();
    o.reset(1);
    o.record(1, &[leaf("d:30", "30")]);
    for generation in 2..=8 {
        o.advance(generation);
    }
    // Seven refreshes: all eight generations are within the cap.
    assert!((1..=8).all(|g| o.allows(g, "d:30", "30")));
    o.advance(9);
    // The eighth refresh drops generation 1, the oldest.
    assert!(!o.is_current(1));
    assert!(!o.allows(1, "d:30", "30"), "generation 1 after 8 more refreshes");
    assert_eq!(o.fallback(1, "d:30", "30"), None);
    // A reply still being built for it offers nothing now.
    o.record(1, &[leaf("d:31", "31")]);
    assert!(!o.allows(9, "d:31", "31"));
    // Generations within the cap still run what was offered.
    assert!((2..=9).all(|g| o.is_current(g) && o.allows(g, "d:30", "30")));
    o.record(2, &[leaf("d:32", "32")]);
    assert!(o.allows(9, "d:32", "32"));
    // Many more refreshes: still the last eight, nothing more.
    for generation in 10..=100 {
        o.advance(generation);
    }
    assert!((93..=100).all(|g| o.is_current(g)));
    assert!((1..=92).all(|g| !o.is_current(g)));
    assert!(o.allows(100, "d:30", "30"), "pairs stay for the window's focus");
}

#[test]
fn a_generation_never_installed_is_not_current_inside_the_cap() {
    // S1-r7: generation 3 was superseded and never installed; it sits
    // between installed ones, within the cap, and still never counts.
    let mut o = Offered::default();
    o.reset(1);
    o.record(1, &[leaf("d:30", "30")]);
    o.advance(2);
    o.advance(4);
    o.advance(5);
    assert!(o.is_current(1) && o.is_current(2) && o.is_current(4) && o.is_current(5));
    assert!(!o.is_current(3));
    assert!(!o.allows(3, "d:30", "30"));
    o.record(3, &[leaf("d:33", "33")]);
    assert!(!o.allows(5, "d:33", "33"));
}
