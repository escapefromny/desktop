//! The contract's error replies, and owning the well-known name.

mod common;

use std::sync::{Arc, Mutex};

use cabbie_config::Feature;
use cabbie_dbus::runtime::RuntimeStore;
use cabbie_dbus::{BUS_NAME, StartError};
use common::bus::Bus;
use common::fake::FakeControl;
use common::service::{Harness, capture};
use zbus::zvariant::Value;

const UNKNOWN_FEATURE: &str = "com.escapefromny.cabbie1.Error.UnknownFeature";
const UNKNOWN_SETTING: &str = "com.escapefromny.cabbie1.Error.UnknownSetting";
const INVALID_VALUE: &str = "com.escapefromny.cabbie1.Error.InvalidValue";

/// Asserts the call fails with `error`, and that nothing reached the
/// engine, nothing was persisted and no signal was sent.
fn assert_refused<B>(h: &mut Harness, method: &str, body: &B, error: &str)
where
    B: zbus::export::serde::ser::Serialize + zbus::zvariant::DynamicType,
{
    let before = h.status();
    let client = h.client.clone();
    let mut result = None;
    let n = h.signals.count(|| {
        result = Some(
            client
                .call_method(
                    Some(BUS_NAME),
                    cabbie_dbus::OBJECT_PATH,
                    Some(cabbie_dbus::INTERFACE),
                    method,
                    body,
                )
                .map(drop),
        );
    });
    match result.unwrap() {
        Err(zbus::Error::MethodError(name, message, _)) => {
            assert_eq!(name.as_str(), error);
            assert!(
                message.is_some_and(|m| !m.is_empty()),
                "error has a message"
            );
        }
        other => panic!("{method}: expected {error}, got {other:?}"),
    }
    assert_eq!(n, 0, "no StatusChanged for a refused call");
    assert!(h.control.calls().is_empty(), "{:?}", h.control.calls());
    assert_eq!(h.status(), before);
    assert!(!h.runtime_path.exists(), "nothing persisted");
}

#[test]
fn set_feature_with_an_unknown_name() {
    let mut h = Harness::start("unknown-feature");
    for name in ["nope", "", "Dialog_Ergo", "dialog_ergo "] {
        assert_refused(&mut h, "SetFeature", &(name, true), UNKNOWN_FEATURE);
    }
}

#[test]
fn set_setting_with_an_unknown_name() {
    let mut h = Harness::start("unknown-setting");
    for name in ["nope", "", "Capslock_Mode", "suspend"] {
        let v = Value::from("caps");
        assert_refused(&mut h, "SetSetting", &(name, v), UNKNOWN_SETTING);
    }
}

#[test]
fn set_setting_with_the_wrong_variant_type() {
    let mut h = Harness::start("wrong-type");
    let cases: Vec<(&str, Value<'static>)> = vec![
        ("capslock_mode", Value::from(true)),
        ("option_chars", Value::from(1u32)),
        ("kbtype_override", Value::from(vec!["auto"])),
        ("forced_numpad", Value::from("true")),
        ("multi_lang", Value::from(1i32)),
        ("pc_layout", Value::Value(Box::new(Value::from("label")))),
    ];
    for (name, v) in cases {
        assert_refused(&mut h, "SetSetting", &(name, v), INVALID_VALUE);
    }
}

#[test]
fn set_setting_with_a_value_not_allowed() {
    let mut h = Harness::start("not-allowed");
    for (name, v) in [
        ("capslock_mode", "CAPS"),
        ("option_chars", "dvorak"),
        ("kbtype_override", ""),
        ("pc_layout", "sideways"),
    ] {
        assert_refused(&mut h, "SetSetting", &(name, Value::from(v)), INVALID_VALUE);
    }
}

#[test]
fn an_engine_refusal_is_invalid_value() {
    let control = FakeControl::default();
    *control.refuse_settings.lock().unwrap() = true;
    let mut h = Harness::start_with("engine-refuses", control);
    let v = Value::from("cmd");
    assert_refused(&mut h, "SetSetting", &("capslock_mode", v), INVALID_VALUE);
}

#[test]
fn wrong_arguments_are_refused_by_the_bus_layer() {
    // The contract names no error for these; zbus answers them itself.
    let h = Harness::start("bad-args");
    assert!(h.call("SetFocus", &("only", "two")).is_err());
    assert!(h.call("SetEnabled", &("yes",)).is_err());
    assert!(h.call("SetFeature", &(true, "dialog_ergo")).is_err());
    assert_eq!(
        h.call("Frobnicate", &()),
        Err("org.freedesktop.DBus.Error.UnknownMethod".into())
    );
    assert!(h.control.calls().is_empty());
}

#[test]
fn a_second_service_fails_with_name_taken_instead_of_queueing() {
    let h = Harness::start("second");
    let (store, _) = RuntimeStore::load(h.fixture.path("other.toml"));
    let (log, _) = capture();
    let second = cabbie_dbus::serve(
        h.bus.builder(),
        FakeControl::default(),
        Arc::new(Mutex::new(store)),
        log,
    );
    let err = second.expect_err("the name is taken");
    assert!(matches!(err, StartError::NameTaken), "{err:?}");
    assert!(err.to_string().contains(BUS_NAME), "{err}");
    assert!(err.to_string().contains("another cabbie"), "{err}");
    // The first service is unaffected.
    h.call("SetFeature", &("user_a", false)).unwrap();
    assert!(!h.status().engine.features.contains(Feature::UserA));
}

#[test]
fn a_name_owned_by_another_program_is_name_taken() {
    let bus = Bus::start();
    let squatter = bus.connect();
    squatter.request_name(BUS_NAME).unwrap();
    let fixture = common::fixture::Fixture::new("squatter");
    let (store, _) = RuntimeStore::load(fixture.path("runtime.toml"));
    let (log, _) = capture();
    let result = cabbie_dbus::serve(
        bus.builder(),
        FakeControl::default(),
        Arc::new(Mutex::new(store)),
        log,
    );
    assert!(matches!(result, Err(StartError::NameTaken)));
}

#[test]
fn dropping_the_service_releases_the_name() {
    let bus = Bus::start();
    let fixture = common::fixture::Fixture::new("release");
    let start = || {
        let (store, _) = RuntimeStore::load(fixture.path("runtime.toml"));
        let (log, _) = capture();
        cabbie_dbus::serve(
            bus.builder(),
            FakeControl::default(),
            Arc::new(Mutex::new(store)),
            log,
        )
    };
    let first = start().unwrap();
    drop(first);
    // The bus frees the name once it sees the socket close, which is not
    // ordered with this thread: wait for the name to lose its owner.
    let dbus = zbus::blocking::fdo::DBusProxy::new(&bus.connect()).unwrap();
    let name = zbus::names::BusName::try_from(BUS_NAME).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while dbus.name_has_owner(name.clone()).unwrap() {
        assert!(std::time::Instant::now() < deadline, "name never released");
        std::thread::yield_now();
    }
    start().expect("the name is free again");
}

#[test]
fn bus_errors_other_than_name_taken_are_reported() {
    let builder =
        zbus::blocking::connection::Builder::address("unix:path=/nonexistent/cabbie-test-bus")
            .unwrap();
    let fixture = common::fixture::Fixture::new("no-bus");
    let (store, _) = RuntimeStore::load(fixture.path("runtime.toml"));
    let (log, _) = capture();
    let err = cabbie_dbus::serve(
        builder,
        FakeControl::default(),
        Arc::new(Mutex::new(store)),
        log,
    )
    .expect_err("no bus there");
    assert!(matches!(err, StartError::Bus(_)), "{err:?}");
    assert!(std::error::Error::source(&err).is_some());
}
