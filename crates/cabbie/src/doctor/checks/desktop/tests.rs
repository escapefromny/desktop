use cabbie_dbus::EngineStatus;
use zbus::zvariant::{OwnedValue, Value};

use super::*;
use crate::doctor::fake::Fake;
use crate::doctor::report::Status as Outcome;

fn wayland() -> Fake {
    Fake::new().env("XDG_SESSION_TYPE", "wayland")
}

fn owned(v: impl Into<Value<'static>>) -> OwnedValue {
    OwnedValue::try_from(v.into()).unwrap()
}

/// A Status() reply as cabbie 0.1.1 sent it: no environment keys.
fn old_reply() -> cabbie_dbus::status::Dict {
    let mut dict = Status::new(EngineStatus::default(), None).to_dict();
    for key in ["desktop", "distro", "desktop_version"] {
        dict.remove(key);
    }
    dict
}

#[test]
fn a_detected_desktop_passes_and_shows_what_cabbie_sees() {
    for session in ["wayland", "x11"] {
        let sys = Fake::new()
            .env("XDG_SESSION_TYPE", session)
            .daemon("gnome", "ubuntu", Some(49));
        assert_eq!(
            check(&sys),
            Finding::pass(
                NAME,
                "cabbie sees desktop gnome, distro ubuntu, desktop_version 49"
            ),
            "{session}"
        );
    }
    let f = check(&wayland().daemon("sway", "", None));
    assert_eq!(f.status, Outcome::Pass);
    assert_eq!(
        f.reason,
        "cabbie sees desktop sway, distro unknown, desktop_version unknown"
    );
}

#[test]
fn a_blank_desktop_in_a_graphical_session_fails() {
    for session in ["wayland", "x11"] {
        let sys = Fake::new()
            .env("XDG_SESSION_TYPE", session)
            .daemon("", "ubuntu", None);
        let f = check(&sys);
        assert_eq!(f.status, Outcome::Fail, "{session}");
        assert_eq!(
            f.reason,
            "the running cabbie detected no desktop: it was started without \
             XDG_CURRENT_DESKTOP, XDG_SESSION_DESKTOP, DESKTOP_SESSION in its environment, \
             so keymaps for a desktop (`when.desktop`, `desktop_version`) never apply"
        );
        assert_eq!(
            f.fix.as_deref(),
            Some(
                "the session must export XDG_CURRENT_DESKTOP to the systemd user manager \
                 (`systemctl --user import-environment XDG_CURRENT_DESKTOP`), then \
                 `systemctl --user restart cabbie.service`"
            )
        );
    }
}

#[test]
fn the_failure_names_the_desktop_this_shell_has() {
    let sys = wayland()
        .env("XDG_CURRENT_DESKTOP", "ubuntu:GNOME")
        .daemon("", "", None);
    let f = check(&sys);
    assert_eq!(f.status, Outcome::Fail);
    assert!(
        f.reason
            .contains("environment (this shell has XDG_CURRENT_DESKTOP=ubuntu:GNOME), so"),
        "{}",
        f.reason
    );
    let blank = wayland()
        .env("XDG_CURRENT_DESKTOP", " ")
        .daemon("", "", None);
    assert!(!check(&blank).reason.contains("this shell"));
}

#[test]
fn an_older_daemon_fails_with_install_and_restart() {
    let f = check(&wayland().daemon_reply(Ok(old_reply())));
    assert_eq!(f.status, Outcome::Fail);
    assert_eq!(
        f.reason,
        format!(
            "the running cabbie ({}) is older than desktop detection, so keymaps for a \
             desktop (`when.desktop`, `desktop_version`) never apply",
            env!("CARGO_PKG_VERSION")
        )
    );
    assert_eq!(
        f.fix.as_deref(),
        Some(
            "install this version (`sh install/install.sh install --with-keys`) and `systemctl --user restart cabbie.service`"
        )
    );
}

#[test]
fn outside_a_graphical_session_there_is_nothing_to_detect() {
    for session in ["tty", "unspecified"] {
        let sys = Fake::new()
            .env("XDG_SESSION_TYPE", session)
            .daemon("", "", None);
        let f = check(&sys);
        assert_eq!(
            f,
            Finding::pass(
                NAME,
                format!(
                    "not a graphical session (XDG_SESSION_TYPE={session}): no desktop to detect"
                )
            )
        );
    }
}

#[test]
fn an_unknown_session_type_warns() {
    for sys in [Fake::new(), Fake::new().env("XDG_SESSION_TYPE", "")] {
        let f = check(&sys.daemon("", "", None));
        assert_eq!(f.status, Outcome::Warn);
        assert_eq!(
            f.reason,
            "cannot tell whether this is a graphical session: XDG_SESSION_TYPE is not set"
        );
        assert_eq!(
            f.fix.as_deref(),
            Some("run doctor inside the desktop session")
        );
    }
}

#[test]
fn a_stopped_daemon_warns() {
    let f = check(&wayland());
    assert_eq!(f.status, Outcome::Warn);
    assert_eq!(
        f.reason,
        "cabbie is not running, so the desktop it detected cannot be checked"
    );
    assert_eq!(
        f.fix.as_deref(),
        Some("`systemctl --user start cabbie.service`, then run doctor again")
    );
}

#[test]
fn an_unreachable_daemon_warns_with_the_reason() {
    let sys = wayland().daemon_reply(Err("cannot connect to the session bus: gone".into()));
    let f = check(&sys);
    assert_eq!(f.status, Outcome::Warn);
    assert_eq!(
        f.reason,
        "cannot ask the running cabbie: cannot connect to the session bus: gone"
    );
}

#[test]
fn an_unreadable_reply_warns_with_the_reason() {
    let mut dict = old_reply();
    dict.insert("desktop_version".into(), owned("forty-nine"));
    let f = check(&wayland().daemon_reply(Ok(dict)));
    assert_eq!(f.status, Outcome::Warn);
    assert_eq!(
        f.reason,
        "cannot read the running cabbie's Status() reply: \
         Status() `desktop_version` has an unknown value `forty-nine`"
    );
    let f = check(&wayland().daemon_reply(Ok(Default::default())));
    assert_eq!(f.status, Outcome::Warn);
    assert!(f.reason.contains("has no `"), "{}", f.reason);
}
