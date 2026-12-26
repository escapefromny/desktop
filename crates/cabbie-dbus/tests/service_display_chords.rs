//! `DisplayChords(app_id s, wm_class s, accels as) -> as` (C1-a) against
//! a private bus: the control's answer, exactly one per accelerator, with
//! no `StatusChanged` and nothing changed.

mod common;

use cabbie_dbus::{BUS_NAME, INTERFACE, OBJECT_PATH};
use common::fake::Call;
use common::service::Harness;

/// Calls `DisplayChords` and returns its reply.
fn display_chords(h: &Harness, app_id: &str, wm_class: &str, accels: &[&str]) -> Vec<String> {
    h.client
        .call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "DisplayChords",
            &(app_id, wm_class, accels),
        )
        .unwrap()
        .body()
        .deserialize::<Vec<String>>()
        .unwrap()
}

fn strings(s: &[&str]) -> Vec<String> {
    s.iter().map(|&s| s.to_owned()).collect()
}

#[test]
fn it_passes_the_question_through_and_returns_the_answer() {
    let h = Harness::start("chords-answer");
    *h.control.chords.lock().unwrap() = strings(&["Cmd-Z", "", "Cmd-Shift-Z"]);
    let accels = ["<Primary>z", "<Super>F12", "<Primary><Shift>z"];
    assert_eq!(
        display_chords(&h, "org.gnome.TextEditor", "gnome-text-editor", &accels),
        ["Cmd-Z", "", "Cmd-Shift-Z"]
    );
    assert_eq!(
        h.control.calls(),
        [Call::DisplayChords(
            "org.gnome.TextEditor".into(),
            "gnome-text-editor".into(),
            strings(&accels),
        )]
    );
}

#[test]
fn it_answers_once_per_accelerator_whatever_the_control_returns() {
    let h = Harness::start("chords-length");
    *h.control.chords.lock().unwrap() = strings(&["Cmd-Z"]);
    assert_eq!(
        display_chords(&h, "a", "b", &["<Primary>z", "<Primary>y", "x"]),
        ["Cmd-Z", "", ""],
        "a short answer is padded with nothing"
    );
    *h.control.chords.lock().unwrap() = strings(&["Cmd-Z", "Cmd-Y", "Cmd-X"]);
    assert_eq!(
        display_chords(&h, "a", "b", &["<Primary>z"]),
        ["Cmd-Z"],
        "a long one is cut"
    );
    assert!(display_chords(&h, "a", "b", &[]).is_empty());
}

#[test]
fn it_changes_nothing_and_sends_no_signal() {
    let mut h = Harness::start("chords-quiet");
    *h.control.chords.lock().unwrap() = strings(&["Cmd-Z"]);
    let before = h.status_dict();
    let client = h.client.clone();
    let n = h.signals.count(|| {
        for _ in 0..3 {
            client
                .call_method(
                    Some(BUS_NAME),
                    OBJECT_PATH,
                    Some(INTERFACE),
                    "DisplayChords",
                    &("a", "b", vec!["<Primary>z"]),
                )
                .unwrap();
        }
    });
    assert_eq!(n, 0);
    assert_eq!(h.status_dict(), before);
    assert!(std::fs::metadata(&h.runtime_path).is_err(), "nothing saved");
}

#[test]
fn arguments_of_the_wrong_type_are_refused() {
    let h = Harness::start("chords-args");
    // zbus refuses a body that does not match `ssas` before the method
    // runs; its error name is zbus's own, so only the refusal is checked.
    let accels: &[&str] = &["<Primary>z"];
    for refused in [
        h.call("DisplayChords", &("a", "b", "<Primary>z")),
        h.call("DisplayChords", &("a", accels)),
        h.call("DisplayChords", &("a", "b", accels, "c")),
    ] {
        assert!(refused.is_err(), "{refused:?}");
    }
    assert!(h.control.calls().is_empty(), "{:?}", h.control.calls());
}
