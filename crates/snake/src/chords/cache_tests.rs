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
fn of_uses_the_app_id_for_both() {
    assert_eq!(
        app("org.example.App"),
        App {
            app_id: "org.example.App".into(),
            wm_class: "org.example.App".into()
        }
    );
}

#[test]
fn a_miss_starts_a_lookup_and_a_hit_does_not() {
    let mut c = Cache::default();
    let a = app("a");
    let plan = c.plan(&a, &v(&["<Primary>w", "F11"]));
    let start = plan.start.expect("a lookup for the misses");
    assert_eq!(start.accels, ["<Primary>w", "F11"]);
    assert_eq!(start.app, a);
    assert_eq!(plan.wait.len(), 1);
    assert_eq!(plan.wait[0].0, start.id);
    let landed = c.land(
        start.id,
        start.epoch,
        &a,
        &start.accels,
        chords(&["Cmd-W", ""]),
    );
    assert_eq!(
        landed,
        Landed {
            kept: true,
            notify: None
        }
    );
    assert_eq!(c.chord(&a, "<Primary>w"), Some("Cmd-W"));
    assert_eq!(
        c.chord(&a, "F11"),
        Some(""),
        "an empty chord is cached as none"
    );
    let again = c.plan(&a, &v(&["<Primary>w", "F11"]));
    assert!(
        again.start.is_none() && again.wait.is_empty(),
        "a hit asked again"
    );
}

#[test]
fn only_the_misses_are_asked_for_and_each_once() {
    let mut c = Cache::default();
    let a = app("a");
    look_up(&mut c, &a, &["<Primary>w"], chords(&["Cmd-W"]));
    let start = c
        .plan(&a, &v(&["<Primary>w", "<Primary>q", "<Primary>q"]))
        .start
        .unwrap();
    assert_eq!(start.accels, ["<Primary>q"]);
}

#[test]
fn the_cache_is_per_app() {
    let mut c = Cache::default();
    look_up(&mut c, &app("a"), &["<Primary>w"], chords(&["Cmd-W"]));
    assert_eq!(c.chord(&app("b"), "<Primary>w"), None);
    assert!(c.plan(&app("b"), &v(&["<Primary>w"])).start.is_some());
}

#[test]
fn a_lookup_in_flight_is_waited_for_not_repeated() {
    let mut c = Cache::default();
    let a = app("a");
    let first = c.plan(&a, &v(&["<Primary>w", "<Primary>q"])).start.unwrap();
    let plan = c.plan(&a, &v(&["<Primary>q", "<Primary>n"]));
    let second = plan.start.expect("a lookup for the uncovered one");
    assert_eq!(second.accels, ["<Primary>n"]);
    let ids: Vec<u64> = plan.wait.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [first.id, second.id]);
    // All covered: wait only.
    let plan = c.plan(&a, &v(&["<Primary>w", "<Primary>n", "<Primary>q"]));
    assert!(plan.start.is_none());
    assert_eq!(plan.wait.len(), 2);
    // Another app's flight covers nothing here.
    assert!(c.plan(&app("b"), &v(&["<Primary>w"])).start.is_some());
}

#[test]
fn landing_closes_nothing_by_itself_the_sender_does() {
    let mut c = Cache::default();
    let a = app("a");
    let plan = c.plan(&a, &v(&["<Primary>w"]));
    let start = plan.start.unwrap();
    let rx = plan.wait[0].1.clone();
    c.land(start.id, start.epoch, &a, &start.accels, chords(&["Cmd-W"]));
    assert!(!rx.is_closed());
    drop(start.done);
    assert!(rx.is_closed(), "waiters are not woken when the lookup ends");
}

#[test]
fn a_new_generation_clears_the_cache() {
    let mut c = Cache::default();
    let a = app("a");
    c.prime(Some(4));
    look_up(&mut c, &a, &["<Primary>w"], chords(&["Cmd-W"]));
    assert_eq!(c.status(Some(4)), StatusEffect::Same);
    assert_eq!(
        c.chord(&a, "<Primary>w"),
        Some("Cmd-W"),
        "the same generation cleared the cache"
    );
    let epoch = c.epoch();
    assert_eq!(c.status(Some(5)), StatusEffect::Changed);
    assert_eq!(c.chord(&a, "<Primary>w"), None);
    assert!(c.epoch() > epoch);
    assert_eq!(c.status(Some(5)), StatusEffect::Same);
}

#[test]
fn an_unknown_generation_then_a_known_one_is_a_change() {
    let mut c = Cache::default();
    assert_eq!(c.status(Some(1)), StatusEffect::Changed);
}

#[test]
fn a_status_without_a_generation_clears_silently() {
    let mut c = Cache::default();
    let a = app("a");
    c.prime(Some(4));
    look_up(&mut c, &a, &["<Primary>w"], chords(&["Cmd-W"]));
    assert_eq!(c.status(None), StatusEffect::Cleared);
    assert_eq!(c.chord(&a, "<Primary>w"), None);
    // The generation is unknown now: any later one is a change.
    assert_eq!(c.status(Some(4)), StatusEffect::Changed);
}

#[test]
fn a_result_started_before_an_invalidation_is_dropped() {
    for invalidate in [
        (|c: &mut Cache| assert_eq!(c.status(Some(9)), StatusEffect::Changed)) as fn(&mut Cache),
        |c: &mut Cache| assert_eq!(c.status(None), StatusEffect::Cleared),
        |c: &mut Cache| c.owner_changed(),
    ] {
        let mut c = Cache::default();
        let a = app("a");
        let plan = c.plan(&a, &v(&["<Primary>w"]));
        let start = plan.start.unwrap();
        c.stopped_waiting(&[start.id], 3);
        invalidate(&mut c);
        let landed = c.land(start.id, start.epoch, &a, &start.accels, chords(&["Cmd-W"]));
        assert_eq!(
            landed,
            Landed {
                kept: false,
                notify: None
            }
        );
        assert_eq!(c.chord(&a, "<Primary>w"), None, "a stale chord was cached");
        // The flight is gone: the next open asks again.
        assert!(c.plan(&a, &v(&["<Primary>w"])).start.is_some());
    }
}

#[test]
fn an_owner_change_forgets_everything() {
    let mut c = Cache::default();
    let a = app("a");
    c.prime(Some(4));
    look_up(&mut c, &a, &["<Primary>w"], chords(&["Cmd-W"]));
    c.owner_changed();
    assert_eq!(c.chord(&a, "<Primary>w"), None);
    // The new owner's generation is unknown until primed.
    c.prime(Some(4));
    assert_eq!(c.status(Some(4)), StatusEffect::Same);
}

#[test]
fn unknown_method_is_remembered_until_the_owner_changes() {
    let mut c = Cache::default();
    let a = app("a");
    let landed = look_up(&mut c, &a, &["<Primary>w"], Outcome::UnknownMethod);
    assert_eq!(
        landed,
        Landed {
            kept: true,
            notify: None
        }
    );
    assert_eq!(c.chord(&a, "<Primary>w"), None, "raw");
    let plan = c.plan(&a, &v(&["<Primary>w", "<Primary>q"]));
    assert!(
        plan.start.is_none() && plan.wait.is_empty(),
        "asked an owner without the method again"
    );
    assert!(c.plan(&app("b"), &v(&["F1"])).start.is_none());
    // A new generation of the same owner does not bring the method.
    assert_eq!(c.status(Some(7)), StatusEffect::Changed);
    assert!(c.plan(&a, &v(&["<Primary>w"])).start.is_none());
    c.owner_changed();
    assert!(
        c.plan(&a, &v(&["<Primary>w"])).start.is_some(),
        "the new owner was not asked"
    );
}

#[test]
fn a_reply_of_the_wrong_length_is_raw_until_the_next_invalidation() {
    for wrong in [
        chords(&["Cmd-W"]),
        chords(&["Cmd-W", "Cmd-Q", "Cmd-N"]),
        chords(&[]),
    ] {
        let mut c = Cache::default();
        let a = app("a");
        let landed = look_up(&mut c, &a, &["<Primary>w", "<Primary>q"], wrong.clone());
        assert_eq!(
            landed,
            Landed {
                kept: true,
                notify: None
            },
            "{wrong:?}"
        );
        assert_eq!(c.chord(&a, "<Primary>w"), Some(""), "{wrong:?}");
        assert_eq!(c.chord(&a, "<Primary>q"), Some(""), "{wrong:?}");
        assert!(
            c.plan(&a, &v(&["<Primary>w"])).start.is_none(),
            "asked again before an invalidation"
        );
        c.status(Some(1));
        assert!(c.plan(&a, &v(&["<Primary>w"])).start.is_some());
    }
}

#[test]
fn a_failure_is_raw_until_the_next_invalidation() {
    let mut c = Cache::default();
    let a = app("a");
    look_up(&mut c, &a, &["<Primary>w"], Outcome::Failed);
    assert_eq!(c.chord(&a, "<Primary>w"), Some(""));
    assert!(c.plan(&a, &v(&["<Primary>w"])).start.is_none());
    c.owner_changed();
    assert!(c.plan(&a, &v(&["<Primary>w"])).start.is_some());
}
