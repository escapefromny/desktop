use super::*;
use crate::doctor::fake::{Fake, exit, ok};
use crate::doctor::report::Status;

/// The unit the installer ships.
const SHIPPED: &str = include_str!("../../../../../../install/cabbie.service");
const PATH: &str = "/usr/local/lib/systemd/user/cabbie.service";
const SHOW: &str = "systemctl --user show cabbie.service --property=LoadState,UnitFileState,ActiveState,FragmentPath";

fn show(load: &str, file_state: &str, active: &str) -> String {
    format!(
        "LoadState={load}\nActiveState={active}\nFragmentPath={PATH}\nUnitFileState={file_state}\n"
    )
}

fn sys(load: &str, file_state: &str, active: &str, unit: &str) -> Fake {
    Fake::new()
        .cmd(SHOW, ok(&show(load, file_state, active)))
        .file(PATH, unit)
        .stat(BINARY, 0, 0, 0o755)
}

#[test]
fn the_shipped_unit_meets_the_spec() {
    assert_eq!(unit_problems(SHIPPED), Vec::<String>::new());
    let sections = ini::parse(SHIPPED);
    let get = |s: &str, k: &str| sections.iter().find(|x| x.name == s).and_then(|x| x.get(k));
    assert_eq!(get("Install", "WantedBy"), Some("graphical-session.target"));
    assert_eq!(get("Service", "Restart"), Some("on-failure"));
    assert_eq!(
        get("Service", "ExecStart"),
        Some("/usr/local/bin/cabbie serve")
    );
    assert_eq!(get("Service", "Type"), Some("dbus"));
    assert_eq!(get("Service", "BusName"), Some("com.escapefromny.cabbie"));
    // keys.md, Permissions and install: a stop that hangs gives up after 5 s.
    assert_eq!(get("Service", "TimeoutStopSec"), Some("5"));
    assert_eq!(exec_program(SHIPPED).as_deref(), Some(BINARY));
}

#[test]
fn enabled_and_running_passes() {
    let f = check(&sys("loaded", "enabled", "active", SHIPPED));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(f.reason, format!("{PATH} is enabled and running"));
}

#[test]
fn enabled_but_not_running_warns() {
    let f = check(&sys("loaded", "enabled", "failed", SHIPPED));
    assert_eq!(f.status, Status::Warn);
    assert_eq!(f.reason, "enabled but failed");
    assert!(
        f.fix
            .unwrap()
            .contains("journalctl --user -u cabbie.service")
    );
}

#[test]
fn not_enabled_fails() {
    for state in ["disabled", "static", "linked", "enabled-runtime", ""] {
        let f = check(&sys("loaded", state, "inactive", SHIPPED));
        assert_eq!(f.status, Status::Fail, "{state}");
        assert_eq!(
            f.fix.as_deref(),
            Some("`systemctl --user enable --now cabbie.service`")
        );
    }
}

#[test]
fn missing_masked_or_broken_units_fail() {
    let f = check(&sys("not-found", "", "inactive", SHIPPED));
    assert_eq!(
        (f.status, f.reason.as_str()),
        (Status::Fail, "not installed")
    );
    let f = check(&sys("masked", "masked", "inactive", SHIPPED));
    assert_eq!(f.reason, "the unit is masked");
    assert!(f.fix.unwrap().contains("unmask"));
    let f = check(&sys("bad-setting", "", "inactive", SHIPPED));
    assert_eq!(f.reason, "the unit did not load (LoadState=bad-setting)");
}

#[test]
fn an_unreadable_unit_file_fails() {
    let sys = Fake::new().cmd(SHOW, ok(&show("loaded", "enabled", "active")));
    let f = check(&sys);
    assert_eq!(f.status, Status::Fail);
    assert!(f.reason.starts_with(&format!("cannot read {PATH}")));
}

#[test]
fn wrong_unit_contents_fail_and_say_what() {
    let unit = "[Service]\nExecStart=/usr/local/bin/cabbie serve\nRestart=always\nTimeoutStopSec=90\n[Install]\nWantedBy=default.target\n";
    let f = check(&sys("loaded", "enabled", "active", unit));
    assert_eq!(f.status, Status::Fail);
    assert_eq!(
        f.reason,
        format!(
            "{PATH}: no WantedBy=graphical-session.target, Restart is not on-failure, TimeoutStopSec is not 5"
        )
    );
    assert_eq!(
        f.fix.as_deref(),
        Some("`sh install/install.sh install --with-keys`")
    );
}

#[test]
fn a_unit_from_0_1_0_without_a_stop_timeout_fails() {
    let unit = SHIPPED.replace("TimeoutStopSec=5\n", "");
    assert!(!unit.contains("TimeoutStopSec"));
    let f = check(&sys("loaded", "enabled", "active", &unit));
    assert_eq!(f.status, Status::Fail);
    assert_eq!(f.reason, format!("{PATH}: TimeoutStopSec is not 5"));
    assert_eq!(
        f.fix.as_deref(),
        Some("`sh install/install.sh install --with-keys`")
    );
}

/// A unit that is right apart from its `TimeoutStopSec` lines.
fn with_timeout(lines: &str) -> String {
    format!(
        "[Service]\nExecStart=x\nRestart=on-failure\n{lines}[Install]\nWantedBy=graphical-session.target\n"
    )
}

#[test]
fn every_spelling_of_five_seconds_passes() {
    // systemd.time(7): a bare number is seconds here; s, sec, second and
    // seconds are the seconds units, and spaces may separate number and unit.
    for value in [
        "5",
        "5s",
        "5sec",
        "5second",
        "5seconds",
        "5 s",
        "5 sec",
        "5  seconds",
    ] {
        let unit = with_timeout(&format!("TimeoutStopSec={value}\n"));
        assert_eq!(unit_problems(&unit), Vec::<String>::new(), "{value}");
        let unit = with_timeout(&format!("TimeoutStopSec = {value} \n"));
        assert_eq!(unit_problems(&unit), Vec::<String>::new(), "{value} padded");
    }
}

#[test]
fn other_stop_timeouts_fail() {
    for value in [
        "", "0", "4", "6", "50", "55", "15", "5.5", "5ms", "5m", "5min", "5h", "5x", "s",
        "infinity", "90s", "5000ms", "2s 3s", "5 s 1s",
    ] {
        let unit = with_timeout(&format!("TimeoutStopSec={value}\n"));
        assert_eq!(
            unit_problems(&unit),
            ["TimeoutStopSec is not 5"],
            "{value:?}"
        );
    }
    // Missing altogether, or only in the wrong section.
    assert_eq!(
        unit_problems(&with_timeout("")),
        ["TimeoutStopSec is not 5"]
    );
    let unit = format!("{}[Unit]\nTimeoutStopSec=5\n", with_timeout(""));
    assert_eq!(unit_problems(&unit), ["TimeoutStopSec is not 5"]);
}

#[test]
fn the_last_stop_timeout_wins() {
    let last = with_timeout("TimeoutStopSec=90\nTimeoutStopSec=5s\n");
    assert_eq!(unit_problems(&last), Vec::<String>::new());
    let overridden = with_timeout("TimeoutStopSec=5\nTimeoutStopSec=90\n");
    assert_eq!(unit_problems(&overridden), ["TimeoutStopSec is not 5"]);
    // An empty assignment resets it to systemd's default (90 s).
    let reset = with_timeout("TimeoutStopSec=5\nTimeoutStopSec=\n");
    assert_eq!(unit_problems(&reset), ["TimeoutStopSec is not 5"]);
    // The last one counts across repeated [Service] sections too.
    let later = format!(
        "{}[Service]\nTimeoutStopSec=1\n",
        with_timeout("TimeoutStopSec=5\n")
    );
    assert_eq!(unit_problems(&later), ["TimeoutStopSec is not 5"]);
}

#[test]
fn a_missing_binary_fails() {
    let no_binary = Fake::new()
        .cmd(SHOW, ok(&show("loaded", "enabled", "active")))
        .file(PATH, SHIPPED);
    let f = check(&no_binary);
    assert_eq!(f.status, Status::Fail);
    assert_eq!(
        f.reason,
        "ExecStart runs /usr/local/bin/cabbie, which does not exist"
    );
    assert_eq!(
        f.fix.as_deref(),
        Some("`sh install/install.sh install --with-keys`")
    );

    let unit = SHIPPED.replace("/usr/local/bin/cabbie", "-/opt/cabbie");
    let f = check(&sys("loaded", "enabled", "active", &unit));
    assert_eq!(f.reason, "ExecStart runs /opt/cabbie, which does not exist");
    assert_eq!(f.fix.as_deref(), Some("install /opt/cabbie"));
}

#[test]
fn systemd_unreachable_warns() {
    let f = check(&Fake::new().cmd(
        SHOW,
        exit(1, "", "Failed to connect to bus: No medium found"),
    ));
    assert_eq!(f.status, Status::Warn);
    assert_eq!(
        f.reason,
        "cannot query systemd: Failed to connect to bus: No medium found"
    );
}

#[test]
fn parses_show_output() {
    let props =
        parse_show("LoadState=loaded\nJunk\nOther=x\nFragmentPath=/a=b\nUnitFileState= enabled \n");
    assert_eq!(
        props,
        Props {
            load: "loaded".into(),
            file_state: "enabled".into(),
            active: String::new(),
            fragment: "/a=b".into(),
        }
    );
}

#[test]
fn unit_list_semantics() {
    // WantedBy is a space-separated list, and an empty value resets it.
    let both = "[Service]\nExecStart=x\nRestart=on-failure\nTimeoutStopSec=5\n[Install]\nWantedBy=default.target graphical-session.target\n";
    assert_eq!(unit_problems(both), Vec::<String>::new());
    let reset = "[Service]\nExecStart=x\nRestart=on-failure\nTimeoutStopSec=5\n[Install]\nWantedBy=graphical-session.target\nWantedBy=\n";
    assert_eq!(
        unit_problems(reset),
        ["no WantedBy=graphical-session.target"]
    );
    // The last Restart wins; keys in the wrong section do not count.
    let last = "[Service]\nExecStart=x\nRestart=on-failure\nRestart=no\nTimeoutStopSec=5\n[Unit]\nWantedBy=graphical-session.target\n";
    assert_eq!(
        unit_problems(last),
        [
            "no WantedBy=graphical-session.target",
            "Restart is not on-failure"
        ]
    );
    assert_eq!(
        unit_problems(""),
        [
            "no WantedBy=graphical-session.target",
            "Restart is not on-failure",
            "TimeoutStopSec is not 5",
            "no ExecStart"
        ]
    );
    assert_eq!(exec_program("[Service]\nExecStart=\n"), None);
    assert_eq!(exec_program("[Unit]\nExecStart=/x\n"), None);
}
