//! The client's connection handling against stand-ins: a fake org.a11y.Bus
//! on a private session bus whose GetAddress points at a private dbus-daemon
//! holding a fake (empty) registry. Only dbus-daemons are started (scrubbed,
//! private, nothing bus-activatable), so this runs in plain `cargo test`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use atspi::{AtspiClient, AtspiError, WindowInfo};
use atspi_support::{Display, Harness};
use zbus::blocking::{connection, Connection};
use zbus::zvariant::OwnedObjectPath;

#[derive(Clone, Default)]
struct FakeA11yBus {
    address: Arc<Mutex<String>>,
    calls: Arc<AtomicUsize>,
}

#[zbus::interface(name = "org.a11y.Bus")]
impl FakeA11yBus {
    fn get_address(&self) -> String {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.address.lock().unwrap().clone()
    }
}

struct EmptyRegistry;

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl EmptyRegistry {
    fn get_children(&self) -> Vec<(String, OwnedObjectPath)> {
        Vec::new()
    }
}

fn registry_on(address: &str) -> Connection {
    connection::Builder::address(address)
        .unwrap()
        .name("org.a11y.atspi.Registry")
        .unwrap()
        .serve_at("/org/a11y/atspi/accessible/root", EmptyRegistry)
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn connects_lazily_reuses_the_connection_and_reconnects_after_a_drop() {
    let Some(mut h) = Harness::start_with(Display::None, false) else {
        return;
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let session = rt.block_on(async {
        zbus::connection::Builder::address(h.session_address.as_str())
            .unwrap()
            .build()
            .await
            .unwrap()
    });
    let client = AtspiClient::new(session);
    let win = WindowInfo {
        window_id: 1,
        pid: 4242,
        ..Default::default()
    };

    // No org.a11y.Bus on the session bus (and nothing can be activated).
    match rt.block_on(client.actions(&win)) {
        Err(AtspiError::Bus(m)) => assert!(m.contains("GetAddress"), "{m}"),
        other => panic!("expected a bus error, got {other:?}"),
    }

    let first = h.start_bus("session", "a1");
    let mut registry = Some(registry_on(&first));
    let fake = FakeA11yBus::default();
    *fake.address.lock().unwrap() = first.clone();
    let _a11y_bus = connection::Builder::address(h.session_address.as_str())
        .unwrap()
        .name("org.a11y.Bus")
        .unwrap()
        .serve_at("/org/a11y/bus", fake.clone())
        .unwrap()
        .build()
        .unwrap();

    let no_app = AtspiError::NoApp {
        pid: 4242,
        app_id: String::new(),
    };
    assert_eq!(rt.block_on(client.actions(&win)).unwrap_err(), no_app);
    assert_eq!(rt.block_on(client.actions(&win)).unwrap_err(), no_app);
    assert_eq!(
        fake.calls.load(Ordering::SeqCst),
        1,
        "one GetAddress, then the connection is reused"
    );

    // The a11y bus goes away and comes back at another address.
    registry.take();
    h.stop_daemon("dbus-a1");
    let second = h.start_bus("session", "a2");
    let _registry2 = registry_on(&second);
    *fake.address.lock().unwrap() = second;

    let err = rt.block_on(client.actions(&win)).unwrap_err();
    assert!(
        matches!(err, AtspiError::Bus(_)),
        "the dead connection surfaces once: {err:?}"
    );
    assert_eq!(rt.block_on(client.actions(&win)).unwrap_err(), no_app);
    assert_eq!(
        fake.calls.load(Ordering::SeqCst),
        2,
        "reconnected through a new GetAddress"
    );
    drop(client);
    drop(rt);
    h.shutdown().unwrap();
}
