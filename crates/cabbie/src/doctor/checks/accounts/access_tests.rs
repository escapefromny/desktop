//! The input group check when the session's access comes from logind's
//! uaccess ACL rather than the group (Brandon, 2026-12-13): PASS when the
//! session can read every keyboard and write /dev/uinput, and only a WARN
//! about membership otherwise.

use super::*;
use crate::doctor::fake::Fake;
use crate::doctor::report::Status;

const PASSWD: &str = "tester:x:1000:1000::/home/tester:/bin/zsh\n";
const STATUS: &str = "Uid:\t1000\t1000\t1000\t1000\nGid:\t1000\t1000\t1000\t1000\nGroups:\t4\n";
const NOT_A_MEMBER: &str = "adm:x:4:tester\ninput:x:994:\n";
const KBD_PATH: &str = "/dev/input/by-path/platform-i8042-serio-0-event-kbd";
const KBD_ID: &str = "/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd";

/// A user outside `input` with these keyboards.
fn sys(group: &str, keyboards: &[&str]) -> Fake {
    let mut fake = Fake::new()
        .file("/etc/group", group)
        .file("/etc/passwd", PASSWD)
        .file("/proc/self/status", STATUS)
        // Not keyboards: never asked about.
        .file("/dev/input/by-path/platform-i8042-serio-1-event-mouse", "")
        .file("/dev/input/by-id/usb-Logitech_USB_Receiver-mouse", "");
    for k in keyboards {
        fake = fake.file(k, "");
    }
    fake
}

/// Every keyboard readable and /dev/uinput writable.
fn granted(fake: Fake, keyboards: &[&str]) -> Fake {
    keyboards
        .iter()
        .fold(fake.access(UINPUT, true), |f, k| f.access(k, false))
}

const PASSED: &str = "tester is not in `input`, but this session can read the keyboards and \
                      write /dev/uinput (logind's uaccess)";

#[test]
fn passes_outside_the_group_when_uaccess_gives_the_keyboards_and_uinput() {
    let both = [KBD_PATH, KBD_ID];
    let f = check(&granted(sys(NOT_A_MEMBER, &both), &both));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(f.reason, PASSED);
    assert_eq!(f.fix, None);

    // by-id alone (a Bluetooth keyboard has no by-path link).
    let f = check(&granted(sys(NOT_A_MEMBER, &[KBD_ID]), &[KBD_ID]));
    assert_eq!(f.status, Status::Pass, "{f:?}");
}

#[test]
fn passes_after_being_added_when_uaccess_already_gives_access() {
    let group = "input:x:994:tester\n";
    let f = check(&granted(sys(group, &[KBD_PATH]), &[KBD_PATH]));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(f.reason, PASSED);
}

#[test]
fn warns_about_membership_when_one_keyboard_is_unreadable() {
    let both = [KBD_PATH, KBD_ID];
    let f = check(&granted(sys(NOT_A_MEMBER, &both), &[KBD_PATH]));
    assert_eq!(f.status, Status::Warn, "{f:?}");
    assert_eq!(f.reason, "tester is not in the `input` group");
    assert_eq!(
        f.fix.as_deref(),
        Some("`sudo usermod -aG input tester`, then log out and back in")
    );
}

#[test]
fn warns_when_uinput_is_readable_but_not_writable() {
    let f = check(
        &sys(NOT_A_MEMBER, &[KBD_PATH])
            .access(KBD_PATH, false)
            .access(UINPUT, false),
    );
    assert_eq!(f.status, Status::Warn, "{f:?}");
    assert_eq!(f.reason, "tester is not in the `input` group");
}

#[test]
fn warns_when_there_is_no_keyboard_to_judge_by() {
    // uinput alone says nothing about the keyboards.
    let f = check(&sys(NOT_A_MEMBER, &[]).access(UINPUT, true));
    assert_eq!(f.status, Status::Warn, "{f:?}");
    assert_eq!(f.reason, "tester is not in the `input` group");
}

#[test]
fn warns_to_log_in_again_when_added_and_uaccess_does_not_give_access() {
    let f = check(&sys("input:x:994:tester\n", &[KBD_PATH]));
    assert_eq!(f.status, Status::Warn, "{f:?}");
    assert_eq!(f.fix.as_deref(), Some("log out and back in"));
}

#[test]
fn no_input_group_passes_with_uaccess_and_fails_without() {
    let f = check(&granted(sys("adm:x:4:tester\n", &[KBD_PATH]), &[KBD_PATH]));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(
        f.reason,
        "there is no `input` group, but this session can read the keyboards and write \
         /dev/uinput (logind's uaccess)"
    );

    let f = check(&sys("adm:x:4:tester\n", &[KBD_PATH]));
    assert_eq!(f.status, Status::Fail, "{f:?}");
    assert_eq!(
        f.fix.as_deref(),
        Some(
            "create it with `sudo groupadd --system input`, then re-run `sh install/install.sh \
             install --with-keys`"
        )
    );
}

#[test]
fn a_member_in_this_session_passes_without_looking_at_access() {
    let f = check(&sys("input:x:1000:\n", &[KBD_PATH]));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(f.reason, "tester is in `input` (gid 1000)");
}

#[test]
fn has_access_reads_only_keyboard_links() {
    assert_eq!(has_access(&sys(NOT_A_MEMBER, &[])), None);
    // A mouse it may read is no keyboard.
    let mouse = "/dev/input/by-path/platform-i8042-serio-1-event-mouse";
    let fake = sys(NOT_A_MEMBER, &[])
        .access(mouse, true)
        .access(UINPUT, true);
    assert_eq!(has_access(&fake), None);
    assert_eq!(has_access(&Fake::new()), None);
    assert_eq!(has_access(&sys(NOT_A_MEMBER, &[KBD_PATH])), Some(false));
    let fake = granted(sys(NOT_A_MEMBER, &[KBD_PATH]), &[KBD_PATH]);
    assert_eq!(has_access(&fake), Some(true));
}
