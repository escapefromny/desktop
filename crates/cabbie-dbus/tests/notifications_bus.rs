//! The notification client against a fake `org.freedesktop.Notifications`
//! on a private bus.

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cabbie_dbus::notifications::{APP_NAME, BusClient, Notification, NotificationClient, Notifier};
use common::bus::Bus;
use common::service::capture;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    app_name: String,
    replaces_id: u32,
    icon: String,
    summary: String,
    body: String,
    actions: Vec<String>,
    urgency: Option<u8>,
    transient: Option<bool>,
    expire_timeout: i32,
}

#[derive(Clone, Default)]
struct FakeNotifications {
    shown: Arc<Mutex<Vec<Shown>>>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl FakeNotifications {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &mut self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let urgency = hints.get("urgency").map(|v| match &**v {
            Value::U8(u) => *u,
            v => panic!("urgency must be a byte, got {v:?}"),
        });
        let transient = hints.get("transient").map(|v| bool::try_from(v).unwrap());
        let mut shown = self.shown.lock().unwrap();
        shown.push(Shown {
            app_name,
            replaces_id,
            icon: app_icon,
            summary,
            body,
            actions,
            urgency,
            transient,
            expire_timeout,
        });
        // IDs a real server would hand out: never 0, and a replaced
        // notification keeps its ID.
        if replaces_id != 0 {
            replaces_id
        } else {
            40 + shown.len() as u32
        }
    }
}

/// A fake that never answers, to exercise the call timeout.
struct Hung;

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Hung {
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        _summary: String,
        _body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        std::future::pending::<u32>().await
    }
}

fn serve<I: zbus::object_server::Interface>(bus: &Bus, iface: I) -> Connection {
    bus.builder()
        .serve_at("/org/freedesktop/Notifications", iface)
        .unwrap()
        .name("org.freedesktop.Notifications")
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn notify_sends_every_field() {
    let bus = Bus::start();
    let fake = FakeNotifications::default();
    let _server = serve(&bus, fake.clone());
    let mut client = BusClient::new(bus.connect());
    let id = client.notify(&Notification::capslock(true), 0).unwrap();
    assert_eq!(id, 41);
    let error = Notification::config_error("a.toml:1:2: bad", 0);
    assert_eq!(client.notify(&error, 7).unwrap(), 7);
    let shown = fake.shown.lock().unwrap().clone();
    assert_eq!(
        shown[0],
        Shown {
            app_name: APP_NAME.into(),
            replaces_id: 0,
            icon: "input-keyboard".into(),
            summary: "Caps Lock on".into(),
            body: String::new(),
            actions: vec![],
            urgency: Some(0),
            transient: Some(true),
            expire_timeout: -1,
        }
    );
    assert_eq!(shown[1].replaces_id, 7);
    assert_eq!(shown[1].urgency, Some(2));
    assert_eq!(shown[1].transient, None, "config errors stay in the list");
    assert!(shown[1].body.starts_with("a.toml:1:2: bad\n"));
}

#[test]
fn notifier_replaces_by_kind_over_the_bus() {
    let bus = Bus::start();
    let fake = FakeNotifications::default();
    let _server = serve(&bus, fake.clone());
    let (log, logs) = capture();
    let notifier = Notifier::spawn(BusClient::new(bus.connect()), log);
    notifier.send(Notification::numlock(true));
    notifier.send(Notification::numlock(false));
    notifier.send(Notification::forced_numpad(false));
    notifier.flush();
    let shown = fake.shown.lock().unwrap().clone();
    let got: Vec<_> = shown
        .iter()
        .map(|s| (s.summary.as_str(), s.replaces_id))
        .collect();
    assert_eq!(
        got,
        [
            ("Num Lock on", 0),
            ("Num Lock off", 41),
            ("Forced numpad off", 0)
        ]
    );
    assert!(logs.lock().unwrap().is_empty());
}

#[test]
fn without_a_notification_daemon_it_fails_soft_and_recovers() {
    let bus = Bus::start();
    let mut client = BusClient::new(bus.connect());
    let err = client.notify(&Notification::text("hello"), 0).unwrap_err();
    assert!(
        err.contains("ServiceUnknown") || err.contains("NameHasNoOwner"),
        "{err}"
    );
    let (log, logs) = capture();
    let notifier = Notifier::spawn(BusClient::new(bus.connect()), log);
    for _ in 0..3 {
        notifier.send(Notification::capslock(true));
    }
    notifier.flush();
    assert_eq!(logs.lock().unwrap().len(), 1, "{:?}", logs.lock().unwrap());
    // The daemon appears: notifications flow again, with nothing to replace.
    let fake = FakeNotifications::default();
    let _server = serve(&bus, fake.clone());
    notifier.send(Notification::capslock(false));
    notifier.flush();
    let shown = fake.shown.lock().unwrap().clone();
    assert_eq!(shown.len(), 1);
    assert_eq!(
        (shown[0].summary.as_str(), shown[0].replaces_id),
        ("Caps Lock off", 0)
    );
    assert_eq!(logs.lock().unwrap().len(), 1);
}

#[test]
fn a_hung_daemon_times_out_instead_of_stalling() {
    let bus = Bus::start();
    let _server = serve(&bus, Hung);
    let conn = bus
        .builder()
        .method_timeout(Duration::from_millis(300))
        .build()
        .unwrap();
    let mut client = BusClient::new(conn);
    let start = Instant::now();
    assert!(client.notify(&Notification::text("x"), 0).is_err());
    assert!(start.elapsed() < Duration::from_secs(10));
}
