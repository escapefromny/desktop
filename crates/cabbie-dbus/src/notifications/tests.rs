use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cabbie_config::{Context, Focus, KbType};

use super::*;
use crate::service::Log;
use crate::status::{DeviceClass, EngineStatus};

#[derive(Clone, Default)]
struct Fake {
    shown: Arc<Mutex<Vec<(Notification, u32)>>>,
    fail: Arc<Mutex<bool>>,
    /// Told the summary of each notification shown, when set.
    seen: Arc<Mutex<Option<Sender<String>>>>,
    /// Told when this copy is dropped, when set.
    on_drop: Option<Sender<()>>,
}

impl Drop for Fake {
    fn drop(&mut self) {
        if let Some(tx) = self.on_drop.take() {
            let _ = tx.send(());
        }
    }
}

impl NotificationClient for Fake {
    fn notify(&mut self, n: &Notification, replaces_id: u32) -> Result<u32, String> {
        if *self.fail.lock().unwrap() {
            return Err("org.freedesktop.DBus.Error.ServiceUnknown".into());
        }
        if let Some(seen) = &*self.seen.lock().unwrap() {
            let _ = seen.send(n.summary.clone());
        }
        let mut shown = self.shown.lock().unwrap();
        shown.push((n.clone(), replaces_id));
        Ok(100 + shown.len() as u32)
    }
}

fn logger() -> (Log, Arc<Mutex<Vec<String>>>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = lines.clone();
    (
        Arc::new(move |l: &str| sink.lock().unwrap().push(l.into())),
        lines,
    )
}

#[test]
fn lock_state_messages() {
    let n = Notification::capslock(true);
    assert_eq!(
        (n.kind, n.summary.as_str(), n.body.as_str()),
        (Kind::CapsLock, "Caps Lock on", "")
    );
    assert!(n.transient);
    assert_eq!(n.urgency, Urgency::Low);
    assert_eq!(Notification::capslock(false).summary, "Caps Lock off");
    assert_eq!(Notification::numlock(true).summary, "Num Lock on");
    assert_eq!(Notification::numlock(false).kind, Kind::NumLock);
    let f = Notification::forced_numpad(false);
    assert_eq!(
        (f.kind, f.summary.as_str()),
        (Kind::ForcedNumpad, "Forced numpad off")
    );
    assert!(!f.body.is_empty());
    assert_ne!(Notification::forced_numpad(true).body, f.body);
}

#[test]
fn config_error_message_names_the_error_and_counts_the_rest() {
    let e = "/u/keys/settings.toml:3:7: unknown key `x`";
    let n = Notification::config_error(e, 0);
    assert_eq!(n.kind, Kind::ConfigError);
    assert_eq!(n.urgency, Urgency::Critical);
    assert!(!n.transient, "stays in the list until read");
    assert_eq!(n.body, format!("{e}\nThe last good config stays in use."));
    assert!(
        Notification::config_error(e, 1)
            .body
            .contains("(and 1 more error)\n")
    );
    assert!(
        Notification::config_error(e, 4)
            .body
            .contains("(and 4 more errors)\n")
    );
}

#[test]
fn ibus_text_and_diagnostics_messages() {
    let i = Notification::ibus_missing();
    assert_eq!(i.kind, Kind::IbusMissing);
    assert!(i.summary.contains("IBus") && !i.body.is_empty());
    let t = Notification::text("Hello");
    assert_eq!(
        (t.kind, t.summary.as_str(), t.body.as_str()),
        (Kind::Text, "Hello", "")
    );
    let engine = EngineStatus {
        context: Context::Gui,
        focus: Focus {
            app_id: "org.gnome.Nautilus".into(),
            wm_class: "nautilus".into(),
            title: "Home".into(),
        },
        ..EngineStatus::default()
    };
    let status = Status::new(engine, None);
    let device = DeviceStatus {
        name: "cabbie-test kbd".into(),
        class: DeviceClass::Keyboard,
        kbtype: Some(KbType::Ibm),
        grabbed: true,
        id: "x".into(),
    };
    let d = Notification::diagnostics(&status, Some(&device));
    assert_eq!(d.kind, Kind::Diagnostics);
    assert_eq!(d.body, Report::new(&status, Some(&device)).to_string());
    assert!(d.body.contains("wm_class: nautilus") && d.body.contains("kbtype: ibm"));
}

#[test]
fn config_flags_gate_their_kinds_only() {
    let all = cabbie_config::Notifications::default();
    let none = cabbie_config::Notifications {
        capslock: false,
        numlock: false,
        forced_numpad: false,
        config_errors: false,
    };
    for kind in [
        Kind::CapsLock,
        Kind::NumLock,
        Kind::ForcedNumpad,
        Kind::ConfigError,
    ] {
        assert!(kind.enabled_in(&all) && !kind.enabled_in(&none), "{kind:?}");
    }
    for kind in [Kind::IbusMissing, Kind::Diagnostics, Kind::Text] {
        assert!(kind.enabled_in(&none), "{kind:?}");
    }
    let only_caps = cabbie_config::Notifications {
        capslock: true,
        ..none
    };
    assert!(Kind::CapsLock.enabled_in(&only_caps));
    assert!(!Kind::NumLock.enabled_in(&only_caps));
}

#[test]
fn a_kind_replaces_its_own_previous_notification() {
    let fake = Fake::default();
    let (log, _) = logger();
    let notifier = Notifier::spawn(fake.clone(), log);
    notifier.send(Notification::capslock(true));
    notifier.send(Notification::numlock(true));
    notifier.send(Notification::capslock(false));
    notifier.send(Notification::text("a"));
    notifier.send(Notification::text("b"));
    notifier.send(Notification::numlock(false));
    notifier.flush();
    let replaces: Vec<_> = fake
        .shown
        .lock()
        .unwrap()
        .iter()
        .map(|(n, r)| (n.summary.clone(), *r))
        .collect();
    assert_eq!(
        replaces,
        [
            ("Caps Lock on".to_owned(), 0),
            ("Num Lock on".to_owned(), 0),
            ("Caps Lock off".to_owned(), 101),
            ("a".to_owned(), 0),
            ("b".to_owned(), 0),
            ("Num Lock off".to_owned(), 102),
        ]
    );
}

#[test]
fn failures_are_logged_once_per_streak() {
    let fake = Fake::default();
    let (log, lines) = logger();
    let notifier = Notifier::spawn(fake.clone(), log);
    *fake.fail.lock().unwrap() = true;
    for _ in 0..3 {
        notifier.send(Notification::capslock(true));
    }
    notifier.flush();
    assert_eq!(lines.lock().unwrap().len(), 1);
    assert!(lines.lock().unwrap()[0].contains("ServiceUnknown"));
    *fake.fail.lock().unwrap() = false;
    notifier.send(Notification::capslock(true));
    notifier.flush();
    assert_eq!(fake.shown.lock().unwrap().len(), 1);
    // A failed notification records no ID to replace.
    assert_eq!(fake.shown.lock().unwrap()[0].1, 0);
    *fake.fail.lock().unwrap() = true;
    notifier.send(Notification::capslock(false));
    notifier.send(Notification::capslock(false));
    notifier.flush();
    assert_eq!(
        lines.lock().unwrap().len(),
        2,
        "a new streak is logged again"
    );
}

#[test]
fn ibus_warning_is_shown_once_per_session_across_clones() {
    let fake = Fake::default();
    let (log, _) = logger();
    let notifier = Notifier::spawn(fake.clone(), log);
    let clone = notifier.clone();
    assert!(notifier.ibus_missing());
    assert!(!notifier.ibus_missing());
    assert!(!clone.ibus_missing());
    clone.flush();
    let shown = fake.shown.lock().unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].0.kind, Kind::IbusMissing);
    // A separate notifier is a separate session.
    drop(shown);
    let (log, _) = logger();
    assert!(Notifier::spawn(fake.clone(), log).ibus_missing());
}

#[test]
fn dropping_every_handle_still_shows_what_was_queued() {
    let fake = Fake::default();
    let (tx, seen) = channel();
    *fake.seen.lock().unwrap() = Some(tx);
    let (dropped_tx, dropped) = channel();
    let mut thread_client = fake.clone();
    thread_client.on_drop = Some(dropped_tx);
    let (log, _) = logger();
    let notifier = Notifier::spawn(thread_client, log);
    let clone = notifier.clone();
    notifier.send(Notification::text("first"));
    clone.send(Notification::text("last words"));
    drop(notifier);
    drop(clone);
    let timeout = Duration::from_secs(10);
    assert_eq!(seen.recv_timeout(timeout).unwrap(), "first");
    assert_eq!(seen.recv_timeout(timeout).unwrap(), "last words");
    // The thread has ended: it dropped its client.
    dropped.recv_timeout(timeout).expect("the thread exits");
}
