use std::time::Duration;

use cabbie_config::{Builtin, Config, Key, Source as File, Sources, Throttle};

use super::*;

fn throttle(pre: u64, post: u64) -> Throttle {
    let text = format!("[throttle]\npre_ms = {pre}\npost_ms = {post}\n");
    let sources = Sources {
        settings: Some(File::new("settings.toml", &text)),
        ..Sources::default()
    };
    let config = Config::from_sources(&sources).expect("valid throttle");
    config.throttle()
}

fn ms(n: u64) -> Step {
    Step::Wait(Duration::from_millis(n))
}

fn pass(key: Key, value: KeyValue) -> OutEvent {
    OutEvent::Key {
        key,
        value,
        source: Source::Passthrough,
    }
}

fn synth(key: Key, value: KeyValue) -> OutEvent {
    OutEvent::Key {
        key,
        value,
        source: Source::Synthetic,
    }
}

fn key(key: Key, value: KeyValue) -> Step {
    Step::Key { key, value }
}

fn run(events: &[OutEvent], t: Throttle) -> Vec<Step> {
    let mut out = Vec::new();
    schedule(events, t, &mut out);
    out
}

#[test]
fn passthrough_is_never_delayed() {
    let events = [
        pass(Key::ESC, KeyValue::Press),
        pass(Key::ESC, KeyValue::Repeat),
        pass(Key::ESC, KeyValue::Release),
    ];
    assert_eq!(
        run(&events, throttle(150, 150)),
        [
            key(Key::ESC, KeyValue::Press),
            key(Key::ESC, KeyValue::Repeat),
            key(Key::ESC, KeyValue::Release),
        ]
    );
}

#[test]
fn the_defaults_are_eight_and_twelve_plus_the_floor() {
    assert_eq!(Throttle::default(), throttle(8, 12));
    let events = [synth(Key::TAB, KeyValue::Press)];
    assert_eq!(
        run(&events, Throttle::default()),
        [ms(9), key(Key::TAB, KeyValue::Press), ms(13)]
    );
}

#[test]
fn a_zero_throttle_keeps_the_one_millisecond_floor() {
    let events = [
        synth(Key::LEFTCTRL, KeyValue::Press),
        synth(Key::TAB, KeyValue::Press),
        synth(Key::TAB, KeyValue::Release),
    ];
    assert_eq!(
        run(&events, throttle(0, 0)),
        [
            ms(1),
            key(Key::LEFTCTRL, KeyValue::Press),
            ms(2),
            key(Key::TAB, KeyValue::Press),
            ms(2),
            key(Key::TAB, KeyValue::Release),
            ms(1),
        ]
    );
}

#[test]
fn consecutive_synthetic_events_merge_post_and_pre() {
    let events = [
        synth(Key::TAB, KeyValue::Press),
        synth(Key::TAB, KeyValue::Release),
    ];
    assert_eq!(
        run(&events, Throttle::default()),
        [
            ms(9),
            key(Key::TAB, KeyValue::Press),
            ms(22),
            key(Key::TAB, KeyValue::Release),
            ms(13),
        ]
    );
}

#[test]
fn the_maximum_throttle() {
    let events = [synth(Key::TAB, KeyValue::Press)];
    assert_eq!(
        run(&events, throttle(150, 150)),
        [ms(151), key(Key::TAB, KeyValue::Press), ms(151)]
    );
}

#[test]
fn a_passthrough_event_after_a_synthetic_one_waits_for_its_post() {
    let events = [
        synth(Key::TAB, KeyValue::Release),
        pass(Key::ESC, KeyValue::Press),
        pass(Key::ESC, KeyValue::Release),
    ];
    assert_eq!(
        run(&events, throttle(3, 5)),
        [
            ms(4),
            key(Key::TAB, KeyValue::Release),
            ms(6),
            key(Key::ESC, KeyValue::Press),
            key(Key::ESC, KeyValue::Release),
        ]
    );
}

#[test]
fn sleep_becomes_a_wait_merged_with_pacing() {
    let events = [
        synth(Key::TAB, KeyValue::Release),
        OutEvent::Sleep(Duration::from_millis(200)),
        synth(Key::ESC, KeyValue::Press),
    ];
    assert_eq!(
        run(&events, throttle(0, 0)),
        [
            ms(1),
            key(Key::TAB, KeyValue::Release),
            ms(202),
            key(Key::ESC, KeyValue::Press),
            ms(1),
        ]
    );
}

#[test]
fn a_zero_sleep_adds_nothing() {
    let events = [
        pass(Key::ESC, KeyValue::Press),
        OutEvent::Sleep(Duration::ZERO),
        pass(Key::ESC, KeyValue::Release),
    ];
    assert_eq!(
        run(&events, Throttle::default()),
        [
            key(Key::ESC, KeyValue::Press),
            key(Key::ESC, KeyValue::Release)
        ]
    );
    let only = [OutEvent::Sleep(Duration::from_millis(5))];
    assert_eq!(run(&only, Throttle::default()), [ms(5)]);
}

#[test]
fn effects_keep_their_place() {
    let events = [
        synth(Key::TAB, KeyValue::Press),
        OutEvent::Effect(Effect::Builtin(Builtin::Diagnostics)),
        pass(Key::ESC, KeyValue::Press),
    ];
    assert_eq!(
        run(&events, throttle(0, 0)),
        [
            ms(1),
            key(Key::TAB, KeyValue::Press),
            ms(1),
            Step::Effect(Effect::Builtin(Builtin::Diagnostics)),
            key(Key::ESC, KeyValue::Press),
        ]
    );
}

#[test]
fn output_is_appended_and_a_trailing_wait_is_merged() {
    let mut out = vec![key(Key::ESC, KeyValue::Press), ms(4)];
    schedule(
        &[synth(Key::TAB, KeyValue::Press)],
        throttle(0, 0),
        &mut out,
    );
    assert_eq!(
        out,
        [
            key(Key::ESC, KeyValue::Press),
            ms(5),
            key(Key::TAB, KeyValue::Press),
            ms(1)
        ]
    );
}

#[test]
fn nothing_in_nothing_out() {
    assert!(run(&[], Throttle::default()).is_empty());
}

#[test]
fn passthrough_into_a_reused_buffer_does_not_grow_it() {
    let events = vec![pass(Key::ESC, KeyValue::Press); 8];
    let mut out = Vec::with_capacity(8);
    schedule(&events, Throttle::default(), &mut out);
    let ptr = out.as_ptr();
    out.clear();
    schedule(&events, Throttle::default(), &mut out);
    assert_eq!(out.len(), 8);
    assert_eq!(out.as_ptr(), ptr, "the buffer was reallocated");
}
