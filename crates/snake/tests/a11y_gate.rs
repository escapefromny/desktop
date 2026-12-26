//! snake uses AT-SPI only while the accessibility bus already runs: on a
//! session bus where `org.a11y.Bus` is bus-activatable but has no owner,
//! a focus with a real pid neither activates it nor uses AT-SPI (review
//! M1b-5, m2). The bus's only activatable service is a fake
//! `org.a11y.Bus` whose command just leaves a marker file, so an
//! activation, which would start the real launcher on a desktop, is seen
//! and harmless.
//!
//! The same holds after a focus that used AT-SPI, when the whole stack
//! stops: `ctx.a11y` is decided per focus, so a menu open or click still
//! reaches the client, which reconnects through GetAddress. That call
//! carries NO_AUTO_START, so it cannot start the bus (review FX-1).

mod a11y_fake;
mod bus_support;

use std::time::{Duration, Instant};

use bus_support::*;
use zbus::blocking::fdo::DBusProxy;

const APP: &str = "org.example.A11yGate";
const CURATED: &str = r#"{"format": 2, "menus": [
    {"role": "file", "label": "File", "items": [
        {"label": "Save", "accel": "<Primary>s", "sources": [{"action": "doc.save"}]}]}
]}"#;

fn call(c: &zbus::blocking::Connection, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> String {
    let reply = c
        .call_method(Some(SNAKE), "/com/escapefromny/snake", Some("com.escapefromny.snake"), method, body)
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    reply.body().deserialize::<String>().unwrap()
}

#[test]
fn an_accessibility_bus_that_is_not_running_is_neither_started_nor_used() {
    let marker = std::env::temp_dir().join(format!("snake-bus-m2-{}", std::process::id())).join("activated");
    let exec = format!("/usr/bin/touch {}", marker.display());
    let bus = Bus::with_services("m2", &[("org.a11y.Bus", &exec)]);
    let menus = bus.home().join(".config/escapefromny/menus");
    std::fs::create_dir_all(&menus).unwrap();
    std::fs::write(menus.join(format!("{APP}.json")), CURATED).unwrap();
    let shipped = bus.path("shipped");
    std::fs::create_dir_all(&shipped).unwrap();
    let c = bus.connect();
    let activatable = DBusProxy::new(&c).unwrap().list_activatable_names().unwrap();
    assert!(activatable.iter().any(|n| n.as_str() == "org.a11y.Bus"), "{activatable:?}");

    let _snake = bus.snake_logged(&[("SNAKE_SHIPPED_MENUS_DIR", shipped.to_str().unwrap())]);
    bus.wait_owned(SNAKE);
    let pid = std::process::id();
    // A curated menu with AT-SPI sources, and an app for steps 3 to 5.
    call(&c, "FocusChanged", &(APP, "One", 1u32, pid, "", "", "", "", ""));
    let file: serde_json::Value = serde_json::from_str(&call(&c, "OpenSubmenu", &("k:file",))).unwrap();
    let save = file["items"].as_array().unwrap().iter().find(|i| i["label"] == "Save").unwrap().clone();
    assert_eq!((save["id"].as_str(), save["accel"].as_str()), (Some(""), Some("<Primary>s")), "{save:?}");
    assert_eq!(call(&c, "ActivateItem", &("a:doc.save", "doc.save")), "");
    call(&c, "FocusChanged", &("org.example.Other", "Two", 2u32, pid, "", "", "", "", ""));
    std::thread::sleep(Duration::from_millis(300));

    let log = bus.snake_out();
    assert_eq!(log.matches("AT-SPI not used").count(), 2, "{log}");
    assert!(bus.owner("org.a11y.Bus").is_none());
    assert!(!marker.exists(), "snake activated org.a11y.Bus\n{log}");

    // The check can see an activation: asking org.a11y.Bus starts it. No
    // reply is awaited (the fake never takes the name, so the bus would
    // answer only at its activation timeout).
    let ask = zbus::Message::method_call("/org/a11y/bus", "GetAddress")
        .unwrap()
        .destination("org.a11y.Bus")
        .unwrap()
        .interface("org.a11y.Bus")
        .unwrap()
        .with_flags(zbus::message::Flags::NoReplyExpected)
        .unwrap()
        .build(&())
        .unwrap();
    c.send(&ask).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marker.exists() {
        assert!(Instant::now() < deadline, "the fake org.a11y.Bus was never activated");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn reconnecting_after_the_accessibility_stack_stopped_does_not_start_it() {
    let marker = std::env::temp_dir().join(format!("snake-bus-fx1s-{}", std::process::id())).join("activated");
    let exec = format!("/usr/bin/touch {}", marker.display());
    let mut w = a11y_fake::World::start_with("fx1", &["One"], &[(APP, CURATED)], &[("org.a11y.Bus", &exec)]);
    w.frame(1).list(&["doc.save"]);
    let activatable = DBusProxy::new(&w.client).unwrap().list_activatable_names().unwrap();
    assert!(activatable.iter().any(|n| n.as_str() == "org.a11y.Bus"), "{activatable:?}");

    // AT-SPI in use: Save is offered as an a: item and runs.
    w.focus(APP, 1);
    assert_eq!(a11y_fake::entry(&w.open("k:file"), "Save")["id"], "a:doc.save", "{}", w.log());
    assert_eq!(w.activate("a:doc.save", "doc.save"), "");
    assert_eq!(w.frame(1).done(), ["doc.save"], "{}", w.log());

    // The whole stack stops; with no new focus, the user opens File and
    // clicks Save again. snake's connection breaks and it asks for the
    // address again.
    w.a11y_gone();
    w.open("k:file");
    assert_eq!(w.activate("a:doc.save", "doc.save"), "");
    w.open("k:file");
    std::thread::sleep(Duration::from_millis(500));

    let log = w.log();
    assert!(log.contains("accessibility bus connection dropped; will reconnect"), "the reconnect was not reached\n{log}");
    assert!(!marker.exists(), "snake bus-activated org.a11y.Bus after the bus stopped\n{log}");
    assert!(w.session.owner("org.a11y.Bus").is_none());
    // The reconnect did ask, and was told there is no such bus.
    assert!(log.contains("GetAddress"), "no GetAddress on reconnect\n{log}");
    assert_eq!(w.frame(1).done(), ["doc.save"], "{log}");
}
