//! Window → application mapping against real GTK4 processes under a
//! headless gnome-shell (tests/atspi_support). Opt-in:
//! `SNAKE_HEADLESS_TESTS=1 cargo test --test atspi_headless_mapping -- --ignored`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use atspi::{AtspiClient, AtspiError, WindowInfo};
use atspi_support::{a11y, enabled, Display, Fixture, Harness, TITLE};

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// The review's A1-2 probe: instance 1 of the fixture is on the registry;
/// instance 2 runs with `GTK_A11Y=none`, so its process has no AT-SPI app.
/// A window of instance 2, with instance 1's registry Name as its app id,
/// must map to nothing, and activation must run nothing anywhere.
#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn a_second_instance_without_a11y_never_maps_to_the_first() {
    if !enabled() {
        return;
    }
    let Some(mut h) = Harness::start(Display::Shell) else {
        return;
    };
    let one = h.spawn_fixture("gtk4");
    let out = h.path("second.out");
    let out_s = out.display().to_string();
    let script = atspi_support::fixture("fixture_gtk4.py");
    let pid = h.spawn_app(
        &["/usr/bin/python3", "-I", &script],
        &[("FIXTURE_OUT", &out_s), ("GTK_A11Y", "none")],
    );
    let two = Fixture {
        pid,
        out,
        ready_after: Default::default(),
    };
    assert!(two.wait_line("ready", 1), "second instance\n{}", h.logs());
    let apps = a11y::apps(&a11y::connect(&h.a11y_address).unwrap()).unwrap();
    eprintln!("registry: {apps:?}");
    assert!(
        apps.iter().all(|(_, p)| *p != two.pid),
        "instance 2 is off the bus"
    );
    let name = apps
        .iter()
        .find(|(_, p)| *p == one.pid)
        .map(|(n, _)| n.clone())
        .expect("instance 1 on the registry");
    let w = WindowInfo {
        window_id: 2,
        pid: two.pid,
        app_id: name.clone(),
        title: TITLE.into(),
    };
    let no_app = AtspiError::NoApp {
        pid: two.pid,
        app_id: name,
    };
    rt().block_on(async {
        let session = zbus::connection::Builder::address(h.session_address.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        let c = AtspiClient::new(session);
        assert_eq!(c.frame(&w).await.unwrap_err(), no_app);
        assert_eq!(c.actions(&w).await.unwrap_err(), no_app);
        for action in ["win.ping", "selection.select-all"] {
            assert_eq!(c.activate(&w, action).await.unwrap_err(), no_app);
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(one.ran(), ["ready"], "nothing ran in instance 1");
    assert_eq!(two.ran(), ["ready"]);
    h.shutdown().unwrap();
}
