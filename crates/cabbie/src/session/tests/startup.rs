//! `cabbie serve`'s start and stop through `run_with`: what keeps it from
//! starting, and what it hands the daemon.

use std::io;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use cabbie_config::Feature;
use cabbie_core::env::Environment;
use cabbie_devices::Mode;
use cabbie_devices::serve::{Serve, ServeError, ServeEvent};
use zbus::blocking::fdo::DBusProxy;

use super::*;
use crate::environment::Readers;
use crate::serve::{process_env, run_with};
use crate::session::{Bus, Env};
use support::rig;

fn run(env: Env, serve: &dyn Fn(Serve) -> Result<String, ServeError>) -> (u8, String) {
    let (tx, rx) = mpsc::channel();
    let f = |opts: Serve, _: Sender<ServeEvent>, _: Receiver<ServeEvent>| serve(opts);
    let mut err = Vec::new();
    let status = run_with(env, &mut err, &f, tx, rx);
    (status, String::from_utf8(err).unwrap())
}

fn never(_: Serve) -> Result<String, ServeError> {
    panic!("must not serve")
}

fn owned(bus: &PrivateBus) -> bool {
    let conn = bus.connect();
    let proxy = DBusProxy::new(&conn).unwrap();
    proxy
        .name_has_owner(cabbie_dbus::BUS_NAME.try_into().unwrap())
        .unwrap()
}

#[test]
fn a_clean_shutdown_exits_zero_and_releases_the_name() {
    let (bus, dir) = (PrivateBus::start(), Dir::new("clean"));
    dir.write("keys/settings.toml", SETTINGS);
    dir.write("state/cabbie/runtime.toml", "[features]\nuser_d = false\n");
    let (mut env, _) = rig::env(&dir, &bus);
    env.environment = gnome();
    let seen = Arc::new(Mutex::new(None));
    let (status, err) = run(env, &|opts| {
        assert!(owned(&bus), "the name is taken before the daemon runs");
        *seen.lock().unwrap() = Some((opts.mode.clone(), opts.features, opts.environment));
        Ok("SIGTERM".into())
    });
    assert_eq!((status, err.as_str()), (0, ""));
    let (mode, features, environment) = seen.lock().unwrap().take().unwrap();
    assert_eq!(mode, Mode::Normal);
    assert_eq!(
        environment,
        gnome(),
        "the daemon gets the detected environment"
    );
    assert!(
        !features.contains(Feature::UserD),
        "runtime.toml is layered on"
    );
    assert!(!owned(&bus));
}

#[test]
fn a_daemon_that_cannot_start_exits_one_with_the_reason() {
    let (bus, dir) = (PrivateBus::start(), Dir::new("uinput"));
    let (env, _) = rig::env(&dir, &bus);
    let (status, err) = run(env, &|_| {
        Err(ServeError::Uinput(io::ErrorKind::PermissionDenied.into()))
    });
    assert_eq!(status, 1);
    assert!(
        err.starts_with("cabbie serve: no permission to write /dev/uinput."),
        "{err}"
    );
    assert!(!owned(&bus));
}

#[test]
fn a_second_cabbie_exits_one_without_serving() {
    let first = Rig::start(Options::default());
    let dir = Dir::new("second");
    let (env, _) = rig::env(&dir, &first.bus);
    let (status, err) = run(env, &never);
    assert_eq!(status, 1);
    assert_eq!(
        err,
        "cabbie serve: com.escapefromny.cabbie is already owned on the session bus; \
         is another cabbie running?\n"
    );
    assert!(first.status().engine.enabled, "the first one still answers");
}

#[test]
fn an_invalid_config_exits_one_after_one_notification() {
    let (bus, dir) = (PrivateBus::start(), Dir::new("bad"));
    let (notes, _conn) = Notifications::serve(&bus);
    dir.write("keys/settings.toml", "nope = 1\n");
    let (env, _) = rig::env(&dir, &bus);
    let (status, err) = run(env, &never);
    assert_eq!(status, 1);
    assert!(
        err.contains("settings.toml:1:1: unknown key `nope`"),
        "{err}"
    );
    assert_eq!(notes.summaries(), ["cabbie: config not loaded"]);
    assert!(!owned(&bus), "the name was never taken");
}

#[test]
fn without_a_bus_it_exits_one() {
    let dir = Dir::new("nobus");
    let bus = PrivateBus::start();
    let (mut env, _) = rig::env(&dir, &bus);
    env.bus = Bus::Address(format!("unix:path={}", dir.join("no-bus").display()));
    let (status, err) = run(env, &never);
    assert_eq!(status, 1);
    assert!(
        err.starts_with("cabbie serve: cannot connect to the session bus: "),
        "{err}"
    );
}

fn gnome() -> Environment {
    Environment {
        desktop: "gnome".into(),
        distro: "ubuntu".into(),
        desktop_version: Some(49),
    }
}

/// Readers over these three closures.
fn readers_of<'a>(
    var: &'a dyn Fn(&str) -> Option<String>,
    file: &'a dyn Fn(&std::path::Path) -> Option<String>,
    run: &'a dyn Fn(&str, &[&str]) -> Option<String>,
) -> Readers<'a> {
    Readers { var, file, run }
}

#[test]
fn the_process_environment_is_detected_into_the_env() {
    let ran = std::cell::Cell::new(0);
    let var = |name: &str| (name == "XDG_CURRENT_DESKTOP").then(|| "ubuntu:GNOME".to_owned());
    let file = |path: &std::path::Path| {
        (path == std::path::Path::new("/etc/os-release")).then(|| "ID=ubuntu\n".to_owned())
    };
    let run = |program: &str, args: &[&str]| {
        ran.set(ran.get() + 1);
        ((program, args) == ("gnome-shell", &["--version"][..]))
            .then(|| "GNOME Shell 49.1\n".to_owned())
    };
    let readers = readers_of(&var, &file, &run);
    let env = process_env(&[], Some(std::path::Path::new("/home/u")), &readers).unwrap();
    assert_eq!(env.environment, gnome());
    assert_eq!(ran.get(), 1);
    assert!(format!("{env:?}").contains("gnome"), "{env:?}");
}

#[test]
fn without_a_home_there_is_no_environment() {
    let ran = std::cell::Cell::new(0);
    let var = |_: &str| None;
    let file = |_: &std::path::Path| None;
    let run = |_: &str, _: &[&str]| {
        ran.set(ran.get() + 1);
        None
    };
    let readers = readers_of(&var, &file, &run);
    assert!(process_env(&[], None, &readers).is_none());
    assert!(process_env(&[], Some(std::path::Path::new("")), &readers).is_none());
    let env = process_env(&[], Some(std::path::Path::new("/home/u")), &readers).unwrap();
    assert_eq!(env.bus, Bus::Session);
    assert_eq!(env.kvm.home, std::path::Path::new("/home/u"));
    assert!(env.runtime.ends_with("cabbie/runtime.toml"));
    assert_eq!(env.environment, Environment::default(), "nothing to read");
    assert_eq!(ran.get(), 0, "no desktop, so nothing run");
}
