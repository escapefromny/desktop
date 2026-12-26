use super::*;
use crate::doctor::fake::{Fake, exit, ok};
use crate::doctor::report::Status;

const IM: &str = "gsettings get org.gnome.desktop.interface gtk-im-module";

fn us() -> OptionCharsSource {
    OptionCharsSource {
        value: OptionChars::Us,
        note: None,
    }
}

fn healthy() -> Fake {
    Fake::new()
        .process(
            10,
            "ibus-daemon",
            &["/usr/bin/ibus-daemon", "--panel", "disable"],
        )
        .cmd(IM, ok("''\n"))
}

#[test]
fn off_needs_nothing() {
    let off = OptionCharsSource {
        value: OptionChars::Off,
        note: None,
    };
    let f = check(&Fake::new(), true, &off);
    assert_eq!(f.status, Status::Pass);
    assert_eq!(f.reason, "option_chars is off; IBus is not needed");
}

#[test]
fn non_interactive_passes_on_a_healthy_session_without_asking() {
    let sys = healthy();
    let f = check(&sys, false, &us());
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert!(sys.asked.borrow().is_empty());
}

#[test]
fn abc_is_checked_too_and_ibus_module_is_accepted() {
    let abc = OptionCharsSource {
        value: OptionChars::Abc,
        note: None,
    };
    let sys = healthy().cmd(IM, ok("'ibus'")).env("GTK_IM_MODULE", "ibus");
    assert_eq!(check(&sys, false, &abc).status, Status::Pass);
}

#[test]
fn a_missing_daemon_fails() {
    let sys = Fake::new()
        .process(1, "systemd", &["/sbin/init"])
        .cmd(IM, ok("''"));
    let f = check(&sys, false, &us());
    assert_eq!(f.status, Status::Fail);
    assert!(f.reason.starts_with("ibus-daemon is not running"));
}

#[test]
fn the_daemon_is_found_by_program_name_too() {
    let sys = Fake::new()
        .process(10, "ibus-daemo", &["/usr/bin/ibus-daemon"])
        .cmd(IM, ok("''"));
    assert_eq!(check(&sys, false, &us()).status, Status::Pass);
}

#[test]
fn a_competing_framework_fails() {
    let sys = healthy().process(11, "fcitx5", &["/usr/bin/fcitx5", "-d"]);
    let f = check(&sys, false, &us());
    assert_eq!(f.status, Status::Fail);
    assert!(f.reason.starts_with("fcitx5 is running"));
}

#[test]
fn another_gtk_im_module_fails() {
    let f = check(&healthy().cmd(IM, ok("'fcitx'")), false, &us());
    assert_eq!(f.status, Status::Fail);
    assert_eq!(
        f.reason,
        "org.gnome.desktop.interface gtk-im-module is 'fcitx', not IBus"
    );
    let f = check(&healthy().cmd(IM, ok("garbled")), false, &us());
    assert_eq!(f.status, Status::Fail);
}

#[test]
fn an_overriding_environment_warns() {
    let f = check(&healthy().env("GTK_IM_MODULE", "xim"), false, &us());
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.starts_with("GTK_IM_MODULE=xim"));
    assert_eq!(
        check(&healthy().env("GTK_IM_MODULE", ""), false, &us()).status,
        Status::Pass
    );
}

#[test]
fn unreadable_state_warns() {
    let f = check(&Fake::new(), false, &us());
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.starts_with("cannot list processes"));
    let sys = Fake::new()
        .process(10, "ibus-daemon", &[])
        .cmd(IM, exit(1, "", "No such key “gtk-im-module”"));
    let f = check(&sys, false, &us());
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.contains("No such key"));
}

#[test]
fn interactive_asks_and_passes_on_the_right_character() {
    let sys = healthy().answer(" é\n");
    let f = check(&sys, true, &us());
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(*sys.asked.borrow(), [question()]);
    assert!(question().contains("Ctrl-Shift-U") && question().contains("e9"));
}

#[test]
fn interactive_fails_on_raw_hex_or_nothing() {
    for typed in ["ue9", "e9", ""] {
        let f = check(&healthy().answer(typed), true, &us());
        assert_eq!(f.status, Status::Fail, "{typed}");
        assert!(f.reason.contains(&format!("{typed:?}")));
    }
}

#[test]
fn interactive_does_not_ask_when_the_framework_is_broken() {
    let sys = Fake::new().no_processes().answer("é");
    assert_eq!(check(&sys, true, &us()).status, Status::Fail);
    assert!(sys.asked.borrow().is_empty());
}

#[test]
fn interactive_without_a_terminal_falls_back() {
    let sys = healthy();
    let f = check(&sys, true, &us());
    assert_eq!(f.status, Status::Pass);
    assert!(f.reason.contains("no terminal"));
    assert_eq!(sys.asked.borrow().len(), 1);
}

#[test]
fn an_assumed_default_is_reported() {
    let assumed = OptionCharsSource {
        value: OptionChars::Us,
        note: Some("settings.toml:3:1: bad".into()),
    };
    let f = check(&healthy(), false, &assumed);
    assert_eq!(f.status, Status::Pass);
    assert!(
        f.reason
            .ends_with("(assumed option_chars = us: settings.toml:3:1: bad)")
    );
    let f = check(&Fake::new().no_processes(), false, &assumed);
    assert!(
        f.reason
            .ends_with("(assumed option_chars = us: settings.toml:3:1: bad)")
    );
}
