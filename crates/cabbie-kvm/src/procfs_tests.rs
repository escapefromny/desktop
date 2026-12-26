use super::*;
use crate::testutil::Scratch;

fn scan_one(argv: &[&str]) -> Option<KvmProcess> {
    let s = Scratch::new("procfs");
    s.process("proc", 42, argv);
    let mut found = scan(&s.join("proc")).unwrap();
    assert!(found.len() <= 1);
    found.pop()
}

#[test]
fn classic_server_and_client_binaries_for_every_product() {
    let cases = [
        ("/usr/bin/deskflow-server", Product::Deskflow, Role::Server),
        ("/usr/bin/deskflow-client", Product::Deskflow, Role::Client),
        ("/usr/bin/synergys", Product::Synergy, Role::Server),
        ("/usr/bin/synergyc", Product::Synergy, Role::Client),
        ("/usr/bin/input-leaps", Product::InputLeap, Role::Server),
        ("/usr/bin/input-leapc", Product::InputLeap, Role::Client),
        ("barriers", Product::Barrier, Role::Server),
        ("/usr/bin/barrierc", Product::Barrier, Role::Client),
    ];
    for (exe, product, role) in cases {
        let p = scan_one(&[exe, "-f", "--no-tray"]).unwrap();
        assert_eq!(
            (p.pid, p.product, p.role),
            (42, product, Some(role)),
            "{exe}"
        );
    }
}

#[test]
fn deskflow_core_is_told_apart_by_its_mode_argument() {
    let server = scan_one(&["/usr/bin/deskflow-core", "server", "--settings", "x"]).unwrap();
    assert_eq!(server.role, Some(Role::Server));
    let client = scan_one(&["/usr/bin/deskflow-core", "client"]).unwrap();
    assert_eq!(client.role, Some(Role::Client));
    let upper = scan_one(&["deskflow-core", "SERVER"]).unwrap();
    assert_eq!(upper.role, Some(Role::Server));
}

#[test]
fn a_mode_after_options_still_counts() {
    let p = scan_one(&["deskflow-core", "--debug", "INFO", "client"]).unwrap();
    assert_eq!(p.role, Some(Role::Client));
}

#[test]
fn first_positional_mode_wins_over_a_screen_named_like_a_mode() {
    let p = scan_one(&["deskflow-core", "client", "--name", "server"]).unwrap();
    assert_eq!(p.role, Some(Role::Client));
}

#[test]
fn missing_or_conflicting_mode_is_unknown() {
    assert_eq!(scan_one(&["deskflow-core"]).unwrap().role, None);
    assert_eq!(scan_one(&["deskflow-core", "--help"]).unwrap().role, None);
    let both = scan_one(&["deskflow-core", "-x", "server", "client"]).unwrap();
    assert_eq!(both.role, None);
}

#[test]
fn synergy_core_binaries_take_a_mode() {
    let p = scan_one(&["/opt/synergy-stream-core", "server"]).unwrap();
    assert_eq!((p.product, p.role), (Product::Synergy, Some(Role::Server)));
}

#[test]
fn log_argument_forms() {
    let spaced = scan_one(&["barriers", "--log", "/tmp/b.log"]).unwrap();
    assert_eq!(spaced.log_arg, Some(PathBuf::from("/tmp/b.log")));
    let short = scan_one(&["barriers", "-l", "/tmp/c.log"]).unwrap();
    assert_eq!(short.log_arg, Some(PathBuf::from("/tmp/c.log")));
    let equals = scan_one(&["barriers", "--log=/tmp/d.log"]).unwrap();
    assert_eq!(equals.log_arg, Some(PathBuf::from("/tmp/d.log")));
    let quoted = scan_one(&["input-leaps", "--log", "\"/tmp/e f.log\""]).unwrap();
    assert_eq!(quoted.log_arg, Some(PathBuf::from("/tmp/e f.log")));
}

#[test]
fn log_argument_without_value_is_ignored() {
    assert_eq!(scan_one(&["barriers", "--log"]).unwrap().log_arg, None);
    assert_eq!(scan_one(&["barriers", "--log", ""]).unwrap().log_arg, None);
    assert_eq!(scan_one(&["barriers", "-f"]).unwrap().log_arg, None);
}

#[test]
fn relative_log_argument_resolves_against_the_process_cwd() {
    let s = Scratch::new("procfs-cwd");
    s.process("proc", 7, &["barriers", "--log", "logs/b.log"]);
    std::os::unix::fs::symlink("/srv/kvm", s.join("proc/7/cwd")).unwrap();
    let p = scan(&s.join("proc")).unwrap().pop().unwrap();
    assert_eq!(p.log_arg, Some(PathBuf::from("/srv/kvm/logs/b.log")));
}

#[test]
fn relative_log_argument_without_a_readable_cwd_is_dropped() {
    assert_eq!(
        scan_one(&["barriers", "--log", "b.log"]).unwrap().log_arg,
        None
    );
}

#[test]
fn unrelated_guis_kernel_threads_and_junk_are_skipped() {
    let s = Scratch::new("procfs-junk");
    s.process("proc", 1, &["/sbin/init"]);
    s.process("proc", 2, &[]);
    s.process("proc", 3, &["/usr/bin/barrier"]);
    s.process("proc", 4, &["/usr/bin/deskflow"]);
    s.process("proc", 5, &["", ""]);
    s.process("proc", 9, &["/usr/bin/barrierc"]);
    s.write("proc/self-ish/cmdline", "barriers\0");
    s.write("proc/meminfo", "MemTotal: 1 kB\n");
    fs::create_dir_all(s.join("proc/77")).unwrap();
    let found = scan(&s.join("proc")).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].pid, 9);
}

#[test]
fn results_are_ordered_by_pid() {
    let s = Scratch::new("procfs-order");
    s.process("proc", 300, &["barriers"]);
    s.process("proc", 20, &["synergyc"]);
    s.process("proc", 1000, &["deskflow-core", "server"]);
    let pids: Vec<u32> = scan(&s.join("proc"))
        .unwrap()
        .iter()
        .map(|p| p.pid)
        .collect();
    assert_eq!(pids, [20, 300, 1000]);
}

#[test]
fn unreadable_proc_root_is_an_error() {
    let s = Scratch::new("procfs-missing");
    assert!(scan(&s.join("nope")).is_err());
}
