use super::*;
use crate::doctor::fake::Fake;
use crate::doctor::report::Status;

const GROUP: &str = "root:x:0:\nadm:x:4:syslog,tester\ninput:x:994:tester\n";
const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\ntester:x:1000:1000::/home/tester:/bin/zsh\n";

fn status(groups: &str) -> String {
    format!(
        "Name:\tcabbie\nUid:\t1000\t1000\t1000\t1000\nGid:\t1000\t1000\t1000\t1000\nGroups:\t{groups}\n"
    )
}

fn sys(group: &str, proc_groups: &str) -> Fake {
    Fake::new()
        .file("/etc/group", group)
        .file("/etc/passwd", PASSWD)
        .file("/proc/self/status", &status(proc_groups))
}

#[test]
fn parses_groups_and_skips_malformed_lines() {
    let groups = parse_groups("a:x:1:\nb:x:2:u,v\nbad\nc:x:nope:\n:x:3:\nd:x:4\n");
    assert_eq!(
        groups,
        [
            Group {
                name: "a".into(),
                gid: 1,
                members: vec![]
            },
            Group {
                name: "b".into(),
                gid: 2,
                members: vec!["u".into(), "v".into()]
            },
        ]
    );
}

#[test]
fn input_gid_lookup() {
    assert_eq!(input_gid(&sys(GROUP, "")), Some(994));
    assert_eq!(input_gid(&sys("root:x:0:\n", "")), None);
    assert_eq!(input_gid(&Fake::new()), None);
}

#[test]
fn parses_proc_status() {
    assert_eq!(
        parse_status(&status("4 994 1000")),
        Some(Me {
            uid: 1000,
            gid: 1000,
            groups: vec![4, 994, 1000]
        })
    );
    assert_eq!(parse_status(&status("")).unwrap().groups, Vec::<u32>::new());
    assert_eq!(parse_status("Uid:\t1\n"), None);
    assert_eq!(parse_status("Uid:\tx\nGid:\t1\n"), None);
}

#[test]
fn user_name_by_uid() {
    assert_eq!(user_name(PASSWD, 1000).as_deref(), Some("tester"));
    assert_eq!(user_name(PASSWD, 0).as_deref(), Some("root"));
    assert_eq!(user_name(PASSWD, 5), None);
    assert_eq!(user_name("junk\n", 0), None);
}

#[test]
fn passes_when_the_session_has_the_group() {
    let f = check(&sys(GROUP, "4 994"));
    assert_eq!(f.status, Status::Pass, "{f:?}");
    assert_eq!(f.reason, "tester is in `input` (gid 994)");
}

#[test]
fn passes_when_input_is_the_primary_group() {
    let f = check(&sys("input:x:1000:\n", ""));
    assert_eq!(f.status, Status::Pass, "{f:?}");
}

#[test]
fn warns_when_added_but_not_logged_in_again() {
    let f = check(&sys(GROUP, "4"));
    assert_eq!(f.status, Status::Warn);
    assert_eq!(f.fix.as_deref(), Some("log out and back in"));
}

#[test]
fn warns_when_not_a_member() {
    let f = check(&sys("input:x:994:someone\n", "4"));
    assert_eq!(f.status, Status::Warn);
    assert_eq!(f.reason, "tester is not in the `input` group");
    assert_eq!(
        f.fix.as_deref(),
        Some("`sudo usermod -aG input tester`, then log out and back in")
    );
}

#[test]
fn warns_with_uid_when_the_user_is_unknown() {
    let f = check(&sys(GROUP, "").file("/etc/passwd", ""));
    assert_eq!(f.status, Status::Warn);
    assert_eq!(f.reason, "uid 1000 is not in the `input` group");
    assert!(f.fix.unwrap().contains("usermod -aG input $USER"));
}

#[test]
fn fails_without_an_input_group() {
    let f = check(&sys("root:x:0:\n", ""));
    assert_eq!(f.status, Status::Fail);
    assert!(f.reason.contains("no `input` group"));
}

#[test]
fn warns_when_state_is_unreadable() {
    assert_eq!(check(&Fake::new()).status, Status::Warn);
    let f = check(&Fake::new().file("/etc/group", GROUP));
    assert_eq!(f.status, Status::Warn);
    assert_eq!(f.reason, "cannot read /proc/self/status");
}
