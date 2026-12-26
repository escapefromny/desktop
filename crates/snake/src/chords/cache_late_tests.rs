//! The cache's late-lookup notifications and its bound.

use super::*;

fn app(id: &str) -> App {
    App::of(id)
}

fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Plans and lands one lookup for `accels` with `outcome`.
fn look_up(c: &mut Cache, a: &App, accels: &[&str], outcome: Outcome) -> Landed {
    let start = c.plan(a, &v(accels)).start.expect("a lookup");
    c.land(start.id, start.epoch, &start.app, &start.accels, outcome)
}

fn chords(items: &[&str]) -> Outcome {
    Outcome::Chords(v(items))
}

#[test]
fn a_late_lookup_notifies_its_focus_once_when_it_brings_a_chord() {
    let mut c = Cache::default();
    let a = app("a");
    let first = c.plan(&a, &v(&["<Primary>w"])).start.unwrap();
    let second = c.plan(&a, &v(&["<Primary>q"])).start.unwrap();
    c.stopped_waiting(&[first.id, second.id], 7);
    let landed = c.land(first.id, first.epoch, &a, &first.accels, chords(&["Cmd-W"]));
    assert_eq!(
        landed,
        Landed {
            kept: true,
            notify: Some(7)
        }
    );
    let landed = c.land(
        second.id,
        second.epoch,
        &a,
        &second.accels,
        chords(&["Cmd-Q"]),
    );
    assert_eq!(
        landed,
        Landed {
            kept: true,
            notify: None
        },
        "notified the same focus twice"
    );
    // A later focus is notified again.
    let third = c.plan(&a, &v(&["<Primary>n"])).start.unwrap();
    c.stopped_waiting(&[third.id], 8);
    let landed = c.land(third.id, third.epoch, &a, &third.accels, chords(&["Cmd-N"]));
    assert_eq!(landed.notify, Some(8));
}

#[test]
fn a_late_lookup_without_a_chord_to_show_notifies_nothing() {
    for outcome in [
        chords(&[""]),
        Outcome::Failed,
        Outcome::UnknownMethod,
        chords(&["Cmd-W", "x"]),
    ] {
        let mut c = Cache::default();
        let a = app("a");
        let start = c.plan(&a, &v(&["<Primary>w"])).start.unwrap();
        c.stopped_waiting(&[start.id], 7);
        let landed = c.land(start.id, start.epoch, &a, &start.accels, outcome.clone());
        assert_eq!(landed.notify, None, "{outcome:?}");
    }
}

#[test]
fn a_lookup_nobody_stopped_waiting_for_notifies_nothing() {
    let mut c = Cache::default();
    let a = app("a");
    let start = c.plan(&a, &v(&["<Primary>w"])).start.unwrap();
    c.stopped_waiting(&[start.id + 100], 7);
    let landed = c.land(start.id, start.epoch, &a, &start.accels, chords(&["Cmd-W"]));
    assert_eq!(landed.notify, None);
}

#[test]
fn the_cache_is_bounded_in_apps() {
    let mut c = Cache::default();
    for n in 0..MAX_APPS {
        look_up(&mut c, &app(&format!("app{n}")), &["F1"], chords(&["F1"]));
    }
    assert_eq!(c.chord(&app("app0"), "F1"), Some("F1"));
    look_up(&mut c, &app("one-more"), &["F1"], chords(&["F1"]));
    assert_eq!(c.chord(&app("app0"), "F1"), None, "grew past the bound");
    assert_eq!(c.chord(&app("one-more"), "F1"), Some("F1"));
    // A known app adds to its own entry without starting over.
    look_up(&mut c, &app("one-more"), &["F2"], chords(&["F2"]));
    assert_eq!(c.chord(&app("one-more"), "F1"), Some("F1"));
}
