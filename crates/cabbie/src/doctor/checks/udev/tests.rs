use super::*;
use crate::doctor::fake::Fake;
use crate::doctor::report::Status;

/// The rule the installer ships.
const SHIPPED: &str = include_str!("../../../../../../install/70-cabbie-input.rules");
const ETC: &str = "/etc/udev/rules.d/70-cabbie-input.rules";
const GROUPS: &str = "input:x:994:tester\n";

fn with_rule(text: &str) -> Fake {
    Fake::new().file(ETC, text).file("/etc/group", GROUPS)
}

fn rule(text: &str) -> Rule {
    udev::parse(text).remove(0)
}

#[test]
fn the_shipped_rule_passes() {
    let f = check(&with_rule(SHIPPED));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(f.reason, format!("{ETC} grants input and uinput"));
}

#[test]
fn the_shipped_rule_meets_the_spec_line_by_line() {
    let rules = udev::parse(SHIPPED);
    assert_eq!(rules.len(), 2);
    for (r, (key, value)) in rules
        .iter()
        .zip([("SUBSYSTEM", "input"), ("KERNEL", "uinput")])
    {
        assert_eq!(r.find(key, &["=="]).unwrap().value, value);
        assert_eq!(r.find("GROUP", &["="]).unwrap().value, "input");
        assert_eq!(r.find("MODE", &["="]).unwrap().value, "0660");
        assert_eq!(r.find("TAG", &["+="]).unwrap().value, "uaccess");
    }
    assert!(grants(&rules[0], &INPUT) && !grants(&rules[0], &UINPUT));
    assert!(grants(&rules[1], &UINPUT) && !grants(&rules[1], &INPUT));
}

#[test]
fn fails_without_any_rule() {
    let f = check(&Fake::new());
    assert_eq!(f.status, Status::Fail);
    assert!(
        f.reason
            .contains("SUBSYSTEM==\"input\" or KERNEL==\"uinput\""),
        "{f:?}"
    );
    assert!(
        f.fix
            .unwrap()
            .contains("install/install.sh install --with-keys")
    );
}

#[test]
fn fails_when_one_half_is_missing() {
    let f = check(&with_rule(
        "SUBSYSTEM==\"input\", GROUP=\"input\", MODE=\"0660\", TAG+=\"uaccess\"",
    ));
    assert_eq!(f.status, Status::Fail);
    assert!(f.reason.contains("KERNEL==\"uinput\""));
    assert!(!f.reason.contains("SUBSYSTEM"));
}

#[test]
fn each_required_assignment_is_needed() {
    let good = r#"KERNEL=="uinput", GROUP="input", MODE="0660", TAG+="uaccess""#;
    assert!(grants(&rule(good), &UINPUT));
    for bad in [
        r#"KERNEL=="uinput", MODE="0660", TAG+="uaccess""#,
        r#"KERNEL=="uinput", GROUP="plugdev", MODE="0660", TAG+="uaccess""#,
        r#"KERNEL=="uinput", GROUP="input", MODE="0666", TAG+="uaccess""#,
        r#"KERNEL=="uinput", GROUP="input", MODE="rw", TAG+="uaccess""#,
        r#"KERNEL=="uinput", GROUP="input", TAG+="uaccess""#,
        r#"KERNEL=="uinput", GROUP="input", MODE="0660""#,
        r#"KERNEL=="uinput", GROUP="input", MODE="0660", TAG-="uaccess""#,
        r#"KERNEL!="uinput", GROUP="input", MODE="0660", TAG+="uaccess""#,
        r#"KERNEL=="uinput*", GROUP="input", MODE="0660", TAG+="uaccess""#,
        r#"KERNEL=="uinput", GROUP=="input", MODE="0660", TAG+="uaccess""#,
    ] {
        assert!(!grants(&rule(bad), &UINPUT), "{bad}");
    }
}

#[test]
fn equivalent_spellings_are_accepted() {
    for ok in [
        r#"KERNEL=="uinput", GROUP:="input", MODE:="660", TAG="uaccess""#,
        r#"ACTION=="add", KERNEL=="uinput", SUBSYSTEM=="misc", GROUP="input", MODE="0660", TAG+="uaccess""#,
        r#"KERNEL=="uinput", OPTIONS+="static_node=uinput", GROUP="input", MODE="0660", TAG+="uaccess""#,
    ] {
        assert!(grants(&rule(ok), &UINPUT), "{ok}");
    }
    let event =
        r#"SUBSYSTEM=="input", KERNEL=="event*", GROUP="input", MODE="0660", TAG+="uaccess""#;
    assert!(grants(&rule(event), &INPUT));
}

#[test]
fn narrowing_matches_do_not_count() {
    for narrow in [
        r#"SUBSYSTEM=="input", ATTRS{name}=="Foo*", GROUP="input", MODE="0660", TAG+="uaccess""#,
        r#"SUBSYSTEM=="input", KERNEL=="mouse*", GROUP="input", MODE="0660", TAG+="uaccess""#,
        r#"SUBSYSTEM=="input", SUBSYSTEM!="input", GROUP="input", MODE="0660", TAG+="uaccess""#,
    ] {
        assert!(!grants(&rule(narrow), &INPUT), "{narrow}");
    }
}

#[test]
fn rules_split_across_files_and_dirs_pass_and_name_both() {
    let sys = Fake::new()
        .file(
            "/usr/lib/udev/rules.d/60-a.rules",
            r#"SUBSYSTEM=="input", GROUP="input", MODE="0660", TAG+="uaccess""#,
        )
        .file(
            "/etc/udev/rules.d/71-b.rules",
            r#"KERNEL=="uinput", GROUP="input", MODE="0660", TAG+="uaccess""#,
        );
    let f = check(&sys);
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert!(
        f.reason
            .contains("60-a.rules and /etc/udev/rules.d/71-b.rules")
    );
}

#[test]
fn an_etc_file_masks_the_same_name_in_usr_lib() {
    let sys = Fake::new()
        .file("/etc/udev/rules.d/70-cabbie-input.rules", "")
        .file("/usr/lib/udev/rules.d/70-cabbie-input.rules", SHIPPED);
    assert_eq!(check(&sys).status, Status::Fail);
}

#[test]
fn a_rule_sorting_after_seat_late_fails() {
    let sys = Fake::new().file("/etc/udev/rules.d/99-cabbie.rules", SHIPPED);
    let f = check(&sys);
    assert_eq!(f.status, Status::Fail);
    assert!(
        f.reason
            .starts_with("99-cabbie.rules sorts after 73-seat-late.rules")
    );
}

#[test]
fn nodes_with_the_right_group_and_mode_pass() {
    let sys = with_rule(SHIPPED)
        .stat("/dev/uinput", 0, 994, 0o660)
        .stat("/dev/input/event0", 0, 994, 0o660)
        .stat("/dev/input/mice", 0, 0, 0o600);
    assert_eq!(check(&sys).status, Status::Pass);
}

#[test]
fn nodes_not_yet_reloaded_warn() {
    let sys = with_rule(SHIPPED).stat("/dev/uinput", 0, 0, 0o600).stat(
        "/dev/input/event0",
        0,
        994,
        0o660,
    );
    let f = check(&sys);
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.contains("/dev/uinput is not input 0660"), "{f:?}");
    assert!(f.fix.unwrap().contains("udevadm trigger"));

    let sys = with_rule(SHIPPED)
        .stat("/dev/input/event0", 0, 994, 0o600)
        .stat("/dev/input/event1", 0, 994, 0o664);
    let f = check(&sys);
    assert_eq!(f.status, Status::Warn);
    assert!(f.reason.contains("/dev/input/event0 (and others)"), "{f:?}");
}

#[test]
fn node_state_is_skipped_without_an_input_group() {
    let sys = Fake::new()
        .file(ETC, SHIPPED)
        .stat("/dev/uinput", 0, 0, 0o600);
    assert_eq!(check(&sys).status, Status::Pass);
}
