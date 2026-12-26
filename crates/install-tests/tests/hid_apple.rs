//! The keys part's hid_apple steps: the modprobe.d options, the live
//! fnmode, and the initramfs rebuild, which runs only when the initramfs
//! holds hid_apple and the options file was just written or removed, or
//! the initramfs lacks it. fnmode and the initramfs are in the scratch
//! root, `lsinitramfs` and `update-initramfs` stubs; nothing here touches
//! the machine (see support/mod.rs).

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Output;

use support::*;

const HOLDS: &str = "usr/lib/modules/7.0/kernel/drivers/hid/hid-apple.ko.zst";
const LACKS: &str = "usr/lib/modules/7.0/kernel/drivers/hid/hid-generic.ko.zst";
const CONF: &str = "etc/modprobe.d/cabbie-hid-apple.conf";

fn initrd(s: &Scratch) -> String {
    let release = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap();
    s.sys(&format!("/boot/initrd.img-{}", release.trim()))
}

/// A scratch with hid_apple loaded (fnmode 3) and an initramfs, readable
/// by the user, whose listing holds `listing`.
fn loaded(tag: &str, listing: &[&str]) -> Scratch {
    let s = Scratch::new(tag);
    write(&s.live_path(FNMODE), "3\n");
    write(std::path::Path::new(&initrd(&s)), "");
    let echo: String = listing.iter().map(|l| format!("echo {l}\n")).collect();
    s.stub_case("lsinitramfs", &format!("echo {LACKS}\n{echo}"));
    s
}

fn live(s: &Scratch, shell: &str, args: &[&str]) -> Output {
    s.live_in(shell, args)
}

/// The calls between loading uinput and enabling cabbie's unit.
fn hid_apple_calls(s: &Scratch) -> String {
    let calls = s.calls();
    let start = calls.find("sudo modprobe uinput\n").unwrap() + "sudo modprobe uinput\n".len();
    let end = calls
        .find("systemctl --user enable cabbie.service\n")
        .unwrap();
    calls[start..end].to_owned()
}

#[test]
fn a_written_options_file_sets_fnmode_and_rebuilds_an_initramfs_holding_hid_apple() {
    for shell in SHELLS {
        let s = loaded(&format!("hid-live-{shell}"), &[HOLDS, CONF]);
        let out = ok(&live(&s, shell, &["install", "--with-keys"]));
        let here = s.repo().join("install").canonicalize().unwrap();
        assert!(
            s.calls().contains(&format!(
                "sudo install -D -m 0644 {}/hid-apple.conf {}\n",
                here.display(),
                s.sys(MODPROBE)
            )),
            "{shell}\n{}",
            s.calls()
        );
        let fnmode = s.sys(FNMODE);
        assert_eq!(
            hid_apple_calls(&s),
            format!(
                "sudo sh -c echo 1 >{fnmode}\nlsinitramfs {}\nsudo update-initramfs -u\n",
                initrd(&s)
            ),
            "{shell}"
        );
        assert!(
            out.contains(&format!(
                "+ sudo sh -c 'echo 1 >{fnmode}'\n# {} holds hid_apple, with its own copy of modprobe.d: rebuild it\n+ sudo update-initramfs -u\n",
                initrd(&s)
            )),
            "{shell}\n{out}"
        );
    }
}

#[test]
fn an_unchanged_options_file_already_in_the_initramfs_needs_no_rebuild() {
    let s = loaded("hid-unchanged", &[HOLDS, CONF]);
    write(&s.live_path(MODPROBE), &asset("hid-apple.conf"));
    let out = ok(&live(&s, "sh", &["install", "--with-keys"]));
    assert!(
        out.contains(&format!("unchanged: {}\n", s.sys(MODPROBE))),
        "{out}"
    );
    assert!(!s.calls().contains("hid-apple.conf"), "{}", s.calls());
    assert!(!s.calls().contains("update-initramfs"), "{}", s.calls());
    assert!(
        out.contains(&format!(
            "# {} holds hid_apple and {} is unchanged, so it needs no rebuild\n",
            initrd(&s),
            s.sys(MODPROBE)
        )),
        "{out}"
    );
}

#[test]
fn an_initramfs_holding_hid_apple_but_not_the_options_file_is_rebuilt() {
    let s = loaded("hid-lacks-conf", &[HOLDS]);
    write(&s.live_path(MODPROBE), &asset("hid-apple.conf"));
    let out = ok(&live(&s, "sh", &["install", "--with-keys"]));
    assert!(
        hid_apple_calls(&s).ends_with("sudo update-initramfs -u\n"),
        "{}",
        s.calls()
    );
    assert!(
        out.contains(&format!(
            "holds hid_apple but not {}: rebuild it\n",
            s.sys(MODPROBE)
        )),
        "{out}"
    );
}

#[test]
fn an_initramfs_without_hid_apple_is_not_rebuilt() {
    let s = loaded(
        "hid-lacks",
        &["usr/lib/modules/7.0/kernel/drivers/hid/hid-appleir.ko"],
    );
    let out = ok(&live(&s, "sh", &["install", "--with-keys"]));
    assert!(
        !hid_apple_calls(&s).contains("update-initramfs"),
        "{}",
        s.calls()
    );
    assert!(
        out.contains("does not hold hid_apple, so it needs no rebuild\n"),
        "{out}"
    );
}

#[test]
fn without_hid_apple_loaded_nothing_is_written_live() {
    let s = loaded("hid-unloaded", &[]);
    fs::remove_file(s.live_path(FNMODE)).unwrap();
    let out = ok(&live(&s, "sh", &["install", "--with-keys"]));
    assert!(!s.calls().contains("sudo sh -c"), "{}", s.calls());
    assert!(
        out.contains(&format!(
            "# hid_apple is not loaded; {} applies when it is\n",
            s.sys(MODPROBE)
        )),
        "{out}"
    );
}

#[test]
fn a_missing_tool_or_initramfs_is_a_note_not_a_failure() {
    let s = loaded("hid-notool", &[HOLDS]);
    s.patch(
        "lib/hid-apple.sh",
        "for tool in lsinitramfs",
        "for tool in efny-test-no-lsinitramfs",
    );
    let out = ok(&live(&s, "sh", &["install", "--with-keys"]));
    assert!(
        out.contains(
            "note: no efny-test-no-lsinitramfs, so the initramfs was not checked for hid_apple"
        ),
        "{out}"
    );
    assert!(!s.calls().contains("initramfs"), "{}", s.calls());
    assert!(out.contains("\ninstalled EscapeFromNY"), "{out}");

    let s = loaded("hid-noinitrd", &[HOLDS]);
    fs::remove_file(initrd(&s)).unwrap();
    let out = ok(&live(&s, "sh", &["install", "--with-keys"]));
    assert!(
        out.contains("so there is no initramfs to check for hid_apple\n"),
        "{out}"
    );
    assert!(!s.calls().contains("initramfs"), "{}", s.calls());

    let s = loaded("hid-nolist", &[HOLDS]);
    s.stub_case("lsinitramfs", "exit 1");
    let out = ok(&live(&s, "sh", &["install", "--with-keys"]));
    assert!(out.contains("note: could not list "), "{out}");
    assert!(!s.calls().contains("update-initramfs"), "{}", s.calls());
}

#[test]
fn an_unreadable_initramfs_is_read_with_sudo_but_not_in_a_dry_run() {
    let s = loaded("hid-root", &[HOLDS]);
    let path = initrd(&s);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(fs::read(&path).is_err(), "precondition: not run as root");
    let out = ok(&live(&s, "sh", &["install", "--with-keys", "--dry-run"]));
    assert_eq!(s.calls(), "", "a dry run runs nothing that needs sudo");
    assert!(
        out.contains(&format!(
            "# if {path} holds hid_apple (reading it needs sudo, which a dry run does not use):\n+ sudo update-initramfs -u\n"
        )),
        "{out}"
    );
    ok(&live(&s, "sh", &["install", "--with-keys"]));
    // The sudo stub runs nothing, so it lists nothing: no rebuild.
    assert!(
        hid_apple_calls(&s).ends_with(&format!("sudo lsinitramfs {path}\n")),
        "{}",
        s.calls()
    );
}

#[test]
fn a_dry_run_reads_a_readable_initramfs_and_only_plans_the_rest() {
    let s = loaded("hid-dry", &[HOLDS]);
    let out = ok(&live(&s, "sh", &["install", "--with-keys", "--dry-run"]));
    assert_eq!(s.calls(), format!("lsinitramfs {}\n", initrd(&s)));
    assert!(out.contains("+ sudo update-initramfs -u\n"), "{out}");
    assert!(
        out.contains(&format!("+ sudo sh -c 'echo 1 >{}'\n", s.sys(FNMODE))),
        "{out}"
    );
}

#[test]
fn live_uninstall_of_cabbies_file_restores_fnmode_and_rebuilds() {
    for shell in SHELLS {
        let s = loaded(&format!("hid-un-{shell}"), &[HOLDS, CONF]);
        write(&s.live_path(MODPROBE), &asset("hid-apple.conf"));
        ok(&live(&s, shell, &["uninstall"]));
        assert!(
            s.calls().contains(&format!(
                "sudo rm -f {}\nsudo sh -c echo 3 >{}\nlsinitramfs {}\nsudo update-initramfs -u\n",
                s.sys(MODPROBE),
                s.sys(FNMODE),
                initrd(&s)
            )),
            "{shell}\n{}",
            s.calls()
        );
    }
}

#[test]
fn live_uninstall_keeps_a_changed_file_and_leaves_fnmode_alone() {
    let s = loaded("hid-un-changed", &[HOLDS]);
    // cabbie's binary makes the keys installed; the changed file alone
    // would not count (keys_kept.rs).
    write_exec(&s.live_path(CABBIE_EXE), "#!/bin/sh\n");
    write(&s.live_path(MODPROBE), "options hid_apple fnmode=2\n");
    let out = ok(&live(&s, "sh", &["uninstall"]));
    assert!(
        out.contains("differs from cabbie's hid-apple.conf"),
        "{out}"
    );
    let calls = s.calls();
    assert!(!calls.contains("cabbie-hid-apple.conf"), "{calls}");
    assert!(!calls.contains("sudo sh -c"), "{calls}");
    assert!(!calls.contains("initramfs"), "{calls}");
}

#[test]
fn staged_uninstall_removes_only_cabbies_file_and_only_plans_the_live_steps() {
    let s = Scratch::new("hid-staged");
    ok(&s.stage(&["install", "--with-keys"]));
    let out = ok(&s.stage(&["uninstall"]));
    assert!(!s.staged(MODPROBE).exists());
    assert!(
        out.contains("skip (DESTDIR): sudo update-initramfs -u (if "),
        "{out}"
    );
    assert_eq!(s.calls(), "");

    ok(&s.stage(&["install", "--with-keys"]));
    fs::write(s.staged(MODPROBE), "options hid_apple fnmode=2\n").unwrap();
    let out = ok(&s.stage(&["uninstall"]));
    assert_eq!(read(&s.staged(MODPROBE)), "options hid_apple fnmode=2\n");
    assert!(!out.contains("update-initramfs"), "{out}");
    assert!(
        out.contains(&format!("kept: {} differs", s.sys(MODPROBE))),
        "{out}"
    );
}

#[test]
fn the_shipped_file_sets_fnmode_1_and_nothing_else() {
    let text = asset("hid-apple.conf");
    let settings: Vec<_> = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(settings, ["options hid_apple fnmode=1"]);
    assert!(text.contains(&format!("Installed to {MODPROBE}.")));
}
