use super::*;
use crate::doctor::fake::{Fake, ok};
use crate::doctor::report::Status;

const USER_UNITS: &str = "systemctl --user list-units --all --plain --no-legend toshy*";
const SYSTEM_UNITS: &str = "systemctl list-units --all --plain --no-legend toshy*";
const USER_FILES: &str = "systemctl --user list-unit-files --plain --no-legend toshy*";

fn proc_(pid: u32, comm: &str, cmdline: &[&str]) -> Process {
    Process {
        pid,
        comm: comm.into(),
        cmdline: cmdline.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn identifies_toshy_processes_by_name_only() {
    assert!(is_toshy(&proc_(1, "toshy-f", &[])));
    assert!(is_toshy(&proc_(
        1,
        "python3",
        &["/usr/bin/python3", "/opt/x/toshy-main.py"]
    )));
    assert!(is_toshy(&proc_(1, "xwaykeyz", &["xwaykeyz", "-c", "x"])));
    assert!(is_toshy(&proc_(1, "python3", &["/opt/bin/toshy-e"])));
    assert!(!is_toshy(&proc_(1, "grep", &["grep", "-r", "toshy"])));
    assert!(!is_toshy(&proc_(
        1,
        "vim",
        &["vim", "x", "toshy_notes.txt"]
    )));
    assert!(!is_toshy(&proc_(1, "zsh", &["/home/toshy/bin/zsh"])));
    assert!(!is_toshy(&proc_(1, "cabbie", &["cabbie", "doctor"])));
}

#[test]
fn reads_the_script_only_for_interpreters() {
    // R-X-C-1: a non-interpreter's first argument is not its program.
    assert!(!is_toshy(&proc_(
        1,
        "grep",
        &["grep", "toshy", "notes.txt"]
    )));
    assert!(!is_toshy(&proc_(
        1,
        "vim",
        &["vim", "/home/u/.config/toshy/toshy_config.py"]
    )));
    assert!(!is_toshy(&proc_(1, "less", &["less", "toshy_config.py"])));
    assert!(!is_toshy(&proc_(1, "python3", &["python3"])));
    assert!(!is_toshy(&proc_(
        1,
        "python3",
        &["python3", "-u", "other.py", "toshy"]
    )));
    assert!(!is_toshy(&proc_(1, "bash", &["bash", "-l"])));
    assert!(!is_toshy(&proc_(1, "?", &[])));

    assert!(is_toshy(&proc_(
        1,
        "python3",
        &["python3", "/opt/x/toshy-main.py"]
    )));
    assert!(is_toshy(&proc_(
        1,
        "python3.12",
        &["python3.12", "-u", "/opt/x/toshy_tray.py"]
    )));
    assert!(is_toshy(&proc_(
        1,
        "bash",
        &["/bin/bash", "/home/u/.local/bin/toshy-config-start"]
    )));
    assert!(is_toshy(&proc_(
        1,
        "sh",
        &["sh", "-e", "/usr/bin/xwaykeyz-wrapper"]
    )));
    assert!(is_toshy(&proc_(
        1,
        "env",
        &["/usr/bin/env", "python3", "-u", "/opt/x/toshy-main.py"]
    )));
    assert!(is_toshy(&proc_(1, "pypy3", &["pypy3", "/opt/x/TOSHY.py"])));
}

#[test]
fn parses_unit_lists() {
    let units = "toshy-a.service loaded active running Toshy config\n\
                 toshy-b.service loaded inactive dead Toshy monitor\n\
                 short line\n";
    assert_eq!(units_in_state(units, 2, "active"), ["toshy-a.service"]);
    assert_eq!(units_in_state(units, 2, "inactive"), ["toshy-b.service"]);
    let files = "toshy-a.service enabled enabled\ntoshy-c.service disabled enabled\n";
    assert_eq!(units_in_state(files, 1, "enabled"), ["toshy-a.service"]);
    assert_eq!(units_in_state("", 1, "enabled"), Vec::<String>::new());
}

#[test]
fn passes_when_nothing_is_found() {
    let sys = Fake::new().process(1, "systemd", &["/sbin/init"]).process(
        2,
        "cabbie",
        &["cabbie", "doctor"],
    );
    let f = check(&sys);
    assert_eq!(f.status, Status::Pass, "{f:?}");
}

#[test]
fn active_units_fail_with_disable_commands() {
    let sys = Fake::new()
        .no_processes()
        .cmd(USER_UNITS, ok("toshy-a.service loaded active running T\n"))
        .cmd(
            SYSTEM_UNITS,
            ok("toshy-d.service loaded active running T\n"),
        );
    let f = check(&sys);
    assert_eq!(f.status, Status::Fail);
    assert_eq!(
        f.reason,
        "Toshy is running (toshy-a.service, toshy-d.service)"
    );
    assert_eq!(
        f.fix.as_deref(),
        Some(
            "`systemctl --user disable --now toshy-a.service`, \
             `sudo systemctl disable --now toshy-d.service`"
        )
    );
}

#[test]
fn a_toshy_process_fails() {
    let sys = Fake::new().process(1, "systemd", &["/sbin/init"]).process(
        4242,
        "python3",
        &["/usr/bin/python3", "/opt/x/toshy-main.py"],
    );
    let f = check(&sys);
    assert_eq!(f.status, Status::Fail);
    assert_eq!(f.reason, "Toshy is running (pid 4242, python3)");
    assert!(f.fix.unwrap().contains("kill 4242"));

    let f = check(&Fake::new().process(7, "xwaykeyz", &[]));
    assert_eq!(f.reason, "Toshy is running (pid 7, xwaykeyz)");
}

#[test]
fn enabled_but_stopped_units_warn() {
    let sys = Fake::new()
        .no_processes()
        .cmd(USER_UNITS, ok("toshy-a.service loaded inactive dead T\n"))
        .cmd(USER_FILES, ok("toshy-a.service enabled enabled\n"));
    let f = check(&sys);
    assert_eq!(f.status, Status::Warn);
    assert!(
        f.reason
            .contains("toshy-a.service will start it at next login")
    );
    assert_eq!(
        f.fix.as_deref(),
        Some("`systemctl --user disable --now toshy-a.service`")
    );
}

#[test]
fn an_unreadable_process_list_warns() {
    let f = check(&Fake::new());
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.starts_with("cannot list processes"));
}
