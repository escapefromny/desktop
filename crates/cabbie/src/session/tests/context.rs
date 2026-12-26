//! `cabbie context` against a session on a private bus.

use crate::context;
use crate::session::Bus;

use super::*;

/// `cabbie context` on `bus`: (status, stdout, stderr).
fn context_on(bus: &PrivateBus) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = context::run(&bus.bus(), &mut out, &mut err);
    (
        status,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn it_prints_the_report_and_the_daemons_state() {
    let rig = Rig::start(Options {
        files: vec![groups(), keymap("one", "{}", "\"Cmd-K\" = \"F9\"")],
        devices: kbd(),
        ..Options::default()
    });
    rig.call("SetFocus", &("org.kitty", "kitty", "~/src"))
        .unwrap();
    let engine = rig.status().engine;
    let (id, generation) = (engine.devices[0].id.clone(), engine.keymap_generation);
    assert!(generation >= 1, "{generation}");
    let (status, out, err) = context_on(&rig.bus);
    assert_eq!((status, err.as_str()), (0, ""));
    assert_eq!(
        out,
        format!(
            "wm_class: kitty\napp_id: org.kitty\ntitle: ~/src\ndevice: none\nkbtype: none\n\
             context: terminal\ngroups: terminals\nkeymaps: one\n\
             enabled: yes\nscreen_focus: yes\nconfig_error: none\nversion: {}\n\
             desktop: (unknown)\ndistro: (unknown)\ndesktop_version: none\n\
             keymap_generation: {generation}\n\
             devices:\n  test kbd: keyboard, kbtype apple, grabbed, id {id}\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn it_shows_a_disabled_daemon_and_a_config_error() {
    let mut rig = Rig::start(Options {
        devices: kbd(),
        ..Options::default()
    });
    rig.call("SetEnabled", &(false,)).unwrap();
    rig.call("SetScreenFocus", &(false,)).unwrap();
    rig.dir.write("keys/settings.toml", "nope = 1\n");
    while rig.status().config_error.is_none() {
        rig.signals.next();
    }
    let (status, out, _) = context_on(&rig.bus);
    assert_eq!(status, 0);
    assert!(out.contains("\nenabled: no\nscreen_focus: no\n"), "{out}");
    let error = rig.status().config_error.unwrap();
    assert!(out.contains(&format!("\nconfig_error: {error}\n")), "{out}");
    assert!(out.contains(", not grabbed, id "), "{out}");
}

#[test]
fn without_devices_it_says_none() {
    let rig = Rig::start(Options::default());
    let (_, out, _) = context_on(&rig.bus);
    assert!(out.ends_with("\ndevices: none\n"), "{out}");
}

#[test]
fn without_a_daemon_it_says_cabbie_is_not_running() {
    let bus = PrivateBus::start();
    assert_eq!(
        context_on(&bus),
        (
            1,
            String::new(),
            "cabbie context: cabbie is not running\n".into()
        )
    );
}

#[test]
fn without_a_bus_it_exits_one() {
    let dir = Dir::new("context-no-bus");
    let bus = Bus::Address(format!("unix:path={}", dir.join("no-bus").display()));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(context::run(&bus, &mut out, &mut err), 1);
    assert!(out.is_empty());
    let err = String::from_utf8(err).unwrap();
    assert!(
        err.starts_with("cabbie context: cannot connect to the session bus: "),
        "{err}"
    );
}

/// Something else on the name, whose `Status()` is not the contract's.
struct Impostor;

#[zbus::interface(name = "com.escapefromny.cabbie1")]
impl Impostor {
    fn status(&self) -> std::collections::HashMap<String, zbus::zvariant::OwnedValue> {
        std::collections::HashMap::new()
    }
}

#[test]
fn a_reply_it_cannot_read_exits_one_with_the_reason() {
    let bus = PrivateBus::start();
    let _impostor = bus
        .bus()
        .builder()
        .unwrap()
        .name(cabbie_dbus::BUS_NAME)
        .unwrap()
        .serve_at(cabbie_dbus::OBJECT_PATH, Impostor)
        .unwrap()
        .build()
        .unwrap();
    let (status, out, err) = context_on(&bus);
    assert_eq!((status, out.as_str()), (1, ""));
    assert!(
        err.starts_with("cabbie context: cannot read the Status() reply: "),
        "{err}"
    );
}

#[test]
fn it_prints_the_daemons_environment() {
    let rig = Rig::start(Options {
        environment: cabbie_core::env::Environment {
            desktop: "gnome".into(),
            distro: "ubuntu".into(),
            desktop_version: Some(49),
        },
        ..Options::default()
    });
    let (status, out, _) = context_on(&rig.bus);
    assert_eq!(status, 0);
    assert!(
        out.contains("\ndesktop: gnome\ndistro: ubuntu\ndesktop_version: 49\n"),
        "{out}"
    );
}

/// A daemon from before `Status()` carried the environment and the
/// generation (0.1.1): the same reply without `desktop`, `distro`,
/// `desktop_version` and `keymap_generation`.
struct OldDaemon(cabbie_dbus::status::Dict);

#[zbus::interface(name = "com.escapefromny.cabbie1")]
impl OldDaemon {
    fn status(&self) -> cabbie_dbus::status::Dict {
        self.0
            .iter()
            .map(|(k, v)| (k.clone(), v.try_clone().unwrap()))
            .collect()
    }
}

/// [`OldDaemon`] on `bus`'s name, until the connection is dropped.
fn serve_old_daemon(bus: &PrivateBus) -> zbus::blocking::Connection {
    let mut dict = cabbie_dbus::Status::new(cabbie_dbus::EngineStatus::default(), None).to_dict();
    for key in ["desktop", "distro", "desktop_version", "keymap_generation"] {
        dict.remove(key);
    }
    bus.bus()
        .builder()
        .unwrap()
        .name(cabbie_dbus::BUS_NAME)
        .unwrap()
        .serve_at(cabbie_dbus::OBJECT_PATH, OldDaemon(dict))
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn an_older_daemon_shows_an_unknown_environment() {
    let bus = PrivateBus::start();
    let _old = serve_old_daemon(&bus);
    let (status, out, err) = context_on(&bus);
    assert_eq!((status, err.as_str()), (0, ""));
    assert!(
        out.contains(
            "\ndesktop: (unknown)\ndistro: (unknown)\ndesktop_version: none\n\
             keymap_generation: 0\n"
        ),
        "{out}"
    );
}
