//! The accelerator an item shows (design R2-1): the keystroke when that is
//! what runs the item, else only the item's own accelerator.

use super::avail::{Avail, Availability};
use super::wire::to_wire;
use super::{Item, Source};

/// Answers by source kind: `enabled` kinds are there and enabled, every
/// other kind is missing.
struct Kinds(&'static [&'static str]);

fn kind(source: &Source) -> &'static str {
    match source {
        Source::GtkAction { .. } => "x",
        Source::AtspiAction { .. } => "a",
        Source::Gtk3Node { .. } => "n",
        Source::Keys { .. } => "keys",
        Source::Url(_) => "url",
        Source::Exec(_) => "exec",
        Source::GMenu { .. } => "g",
        Source::Dbusmenu { .. } => "d",
    }
}

impl Availability for Kinds {
    fn check(&self, _: &Item, source: &Source) -> Avail {
        if self.0.contains(&kind(source)) {
            Avail::Enabled
        } else {
            Avail::Missing
        }
    }
}

fn keys(accel: &str) -> Source {
    Source::Keys {
        accel: accel.into(),
    }
}

fn x(name: &str) -> Source {
    Source::GtkAction {
        name: name.into(),
        target: None,
    }
}

/// (id, accel, fallback_keys) as sent.
fn sent(item: &Item, avail: &dyn Availability) -> (String, String, String) {
    let mi = to_wire(item, avail);
    (mi.id, mi.accel, mi.fallback_keys)
}

fn s(id: &str, accel: &str, fallback: &str) -> (String, String, String) {
    (id.into(), accel.into(), fallback.into())
}

#[test]
fn an_action_backed_item_never_shows_its_fallback_keystroke() {
    let quit = Item::item("Quit")
        .with_source(x("app.quit"))
        .with_source(keys("<Primary>q"));
    assert_eq!(sent(&quit, &Kinds(&["x", "keys"])), s("x:app.quit", "", ""));
    let undo = Item::item("Undo")
        .with_source(Source::AtspiAction {
            name: "win.undo".into(),
        })
        .with_source(keys("<Primary>z"));
    assert_eq!(sent(&undo, &Kinds(&["a", "keys"])), s("a:win.undo", "", ""));
    let save = Item::item("Save")
        .with_source(Source::GMenu {
            action: "win.save".into(),
            target: None,
        })
        .with_source(keys("<Primary>s"));
    assert_eq!(sent(&save, &Kinds(&["g", "keys"])), s("g:win.save", "", ""));
}

#[test]
fn an_item_run_by_its_keystroke_shows_that_keystroke() {
    // The action is missing now: the keystroke runs the item and is shown.
    let quit = Item::item("Quit")
        .with_source(x("app.quit"))
        .with_source(keys("<Primary>q"));
    assert_eq!(sent(&quit, &Kinds(&["keys"])), s("", "<Primary>q", ""));
    // What is sent, even when the item's own accelerator says otherwise.
    let redo = quit.clone().with_accel("<Primary><Shift>z");
    let redo = Item {
        label: "Redo".into(),
        sources: vec![x("win.redo"), keys("<Primary>y")],
        ..redo
    };
    assert_eq!(sent(&redo, &Kinds(&["keys"])), s("", "<Primary>y", ""));
    // A plain keystroke item (a curated one, a snake default).
    assert_eq!(
        sent(&Item::keys("Copy", "<Primary>c"), &Kinds(&["keys"])),
        s("", "<Primary>c", "")
    );
}

#[test]
fn the_apps_own_accelerator_is_shown_whatever_runs_the_item() {
    let own =
        |source: Source, accel: &str| Item::item("Thing").with_source(source).with_accel(accel);
    assert_eq!(
        sent(&own(x("win.thing"), "<Primary>t"), &Kinds(&["x"])),
        s("x:win.thing", "<Primary>t", "")
    );
    let gtk3 = own(
        Source::Gtk3Node {
            path: "/n/1".into(),
        },
        "<Primary>n",
    );
    assert_eq!(sent(&gtk3, &Kinds(&["n"])), s("n:/n/1", "<Primary>n", ""));
    assert_eq!(
        sent(&own(Source::Dbusmenu { id: 4 }, "Ctrl+C"), &Kinds(&["d"])),
        s("d:4", "Ctrl+C", "")
    );
    let gmenu = own(
        Source::GMenu {
            action: "app.new".into(),
            target: None,
        },
        "<Primary>n",
    );
    assert_eq!(
        sent(&gmenu, &Kinds(&["g"])),
        s("g:app.new", "<Primary>n", "")
    );
    // Curated url and exec items keep the accelerator their menu gives.
    let url = own(Source::Url("https://x.org".into()), "F1");
    assert_eq!(to_wire(&url, &Kinds(&["url"])).accel, "F1");
    let exec = own(Source::Exec("true".into()), "<Primary>e");
    assert_eq!(to_wire(&exec, &Kinds(&["exec"])).accel, "<Primary>e");
}

#[test]
fn the_widget_action_fallback_is_sent_but_not_shown() {
    // A1-11: sent only after the action failed, so not shown.
    let paste = Item::item("Paste")
        .with_source(Source::AtspiAction {
            name: "clipboard.paste".into(),
        })
        .with_source(keys("<Primary>v"));
    assert_eq!(
        sent(&paste, &Kinds(&["a", "keys"])),
        s("a:clipboard.paste", "", "<Primary>v")
    );
    // With an accelerator of its own (the app's), that one is shown.
    let own = paste.with_accel("<Primary>v");
    assert_eq!(
        sent(&own, &Kinds(&["a", "keys"])),
        s("a:clipboard.paste", "<Primary>v", "<Primary>v")
    );
}

#[test]
fn an_item_with_no_source_available_shows_only_its_own_accelerator() {
    let about = Item::item("About").with_source(x("app.about"));
    let mi = to_wire(&about, &Kinds(&[]));
    assert!(!mi.enabled);
    assert_eq!(mi.accel, "");
    let mi = to_wire(&about.with_accel("F12"), &Kinds(&[]));
    assert_eq!((mi.enabled, mi.accel.as_str()), (false, "F12"));
}

#[test]
fn a_disabled_action_stops_the_search_and_shows_no_fallback() {
    struct Disabled;
    impl Availability for Disabled {
        fn check(&self, _: &Item, source: &Source) -> Avail {
            match source {
                Source::AtspiAction { .. } => Avail::Disabled,
                _ => Avail::Enabled,
            }
        }
    }
    // L1-4: a known action absent from the live list greys the item out.
    let print = Item::item("Print")
        .with_source(Source::AtspiAction {
            name: "page.print".into(),
        })
        .with_source(keys("<Primary>p"));
    let mi = to_wire(&print, &Disabled);
    assert_eq!(
        (mi.id.as_str(), mi.enabled, mi.accel.as_str()),
        ("a:page.print", false, "")
    );
}
