//! The dock program, efny-dock (DP-5): built with snake from this
//! checkout, installed to its one fixed path by staging it beside the old
//! one and renaming it over it, so a running dock keeps its inode; a
//! failed build or copy leaves everything as it was; uninstall removes it
//! and only it. Nothing here touches the machine (see support/mod.rs).

mod support;

use std::fs;
use std::os::unix::fs::MetadataExt;

use support::*;

/// A neighbour in the dock's directory, kept through everything.
const OTHER: &str = "/usr/local/bin/other";

/// Every option combination installs the dock, under dash and bash.
#[test]
fn every_install_stages_the_dock_with_the_binaries_mode() {
    for shell in SHELLS {
        for args in [
            &["install"][..],
            &["install", "--with-keys"],
            &["install", "--without-keys"],
            &["install", "--with-gtk4-menus"],
            &["install", "--without-gtk4-menus"],
        ] {
            let s = Scratch::new(&format!("dock-opts-{shell}"));
            let out = ok(&s.stage_in(shell, args));
            let exe = s.staged(EFNY_DOCK_EXE);
            assert_eq!(read(&exe), stubs::dock_bin("built"), "{shell} {args:?}");
            assert_eq!(mode(&exe), 0o755, "{shell} {args:?}");
            assert_eq!(mode(&s.staged(SNAKE_EXE)), mode(&exe), "as snake");
            assert!(!s.staged(DOCK_NEW).exists(), "{shell} {args:?}");
            assert!(
                out.contains("\nA running efny-dock, efny-menubar or efny-settings goes on with the binary it started from; each runs the new one from its next start.\nGNOME Shell loads"),
                "{shell}\n{out}"
            );
            assert!(
                s.builds()
                    .lines()
                    .next()
                    .unwrap()
                    .contains(" -p escapefromny -p efny-dock"),
                "{}",
                s.builds()
            );
        }
    }
}

#[test]
fn an_upgrade_renames_the_new_dock_over_the_old_one_and_a_running_dock_keeps_its_inode() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("dock-inode-{shell}"));
        ok(&s.stage_in(shell, &["install"]));
        let exe = s.staged(EFNY_DOCK_EXE);
        // A running dock holds the inode it started from; a hard link
        // stands in for it.
        let held = s.dir.join("running-dock");
        fs::hard_link(&exe, &held).unwrap();
        let before = fs::metadata(&exe).unwrap().ino();
        s.set_bin("efny-dock", &stubs::dock_bin("v2"));
        ok(&s.stage_in(shell, &["install"]));
        assert_eq!(read(&exe), stubs::dock_bin("v2"), "{shell}: the next start");
        assert_ne!(fs::metadata(&exe).unwrap().ino(), before, "{shell}");
        assert_eq!(
            read(&held),
            stubs::dock_bin("built"),
            "{shell}: the old inode is not written into"
        );
        assert_eq!(fs::metadata(&held).unwrap().ino(), before);
        assert_eq!(mode(&exe), 0o755);
        assert!(!s.staged(DOCK_NEW).exists(), "{shell}");
    }
}

#[test]
fn a_staged_copy_an_interrupted_install_left_is_replaced() {
    let s = Scratch::new("dock-leftover");
    write(&s.staged(DOCK_NEW), "partial\n");
    ok(&s.stage(&["install"]));
    assert_eq!(read(&s.staged(EFNY_DOCK_EXE)), stubs::dock_bin("built"));
    assert!(!s.staged(DOCK_NEW).exists());
}

#[test]
fn a_dock_reporting_another_version_is_refused_before_any_change() {
    for (bin, needle) in [
        (
            "#!/bin/sh\necho 'efny-dock 0.1.0'\n",
            "reports 'efny-dock 0.1.0', not 'efny-dock 0.2.0'; nothing was changed",
        ),
        (
            "#!/bin/sh\nexit 1\n",
            "/cargo/release/efny-dock --version failed; nothing was changed",
        ),
        // A program that knows no --version and would start instead.
        (
            "#!/bin/sh\necho 'dock started'\n",
            "reports 'dock started', not 'efny-dock 0.2.0'",
        ),
    ] {
        let s = Scratch::new("dock-version");
        s.set_bin("efny-dock", bin);
        refused(&s.stage(&["install"]), 1, needle);
        assert!(!s.dest().exists(), "{needle}");
        assert!(s.builds_left().is_empty());
        assert_eq!(s.calls(), "");
    }
}

#[test]
fn a_failed_dock_build_changes_nothing() {
    let s = Scratch::new("dock-build-fail");
    s.old_install(true, true);
    let before = tree_files(&s.dest());
    // cargo exits non-zero when the efny-dock package fails to build.
    s.stub(
        "cargo",
        "#!/bin/sh\ncase \"$*\" in *'-p efny-dock'*) echo 'error: could not compile `efny-dock`' >&2; exit 101 ;; esac\nexit 0\n",
    );
    let out = s.stage(&["install"]);
    assert_eq!(out.status.code(), Some(101), "{}", stderr(&out));
    assert!(stderr(&out).contains("could not compile `efny-dock`"));
    assert_eq!(tree_files(&s.dest()), before);
    assert!(s.builds_left().is_empty());
}

/// A stub `install` that fails for the dock's staged copy and runs the
/// real one for everything else.
fn failing_dock_copy(s: &Scratch) {
    s.stub(
        "install",
        "#!/bin/sh\ncase \"$*\" in *.efny-dock.new*) echo 'install: No space left on device' >&2; exit 1 ;; esac\nexec /usr/bin/install \"$@\"\n",
    );
}

#[test]
fn a_failed_dock_copy_leaves_everything_as_it_was() {
    for keys in [&["install"][..], &["install", "--without-keys"]] {
        let s = Scratch::new("dock-copy-fail");
        s.old_install(true, true);
        write_exec(&s.staged(EFNY_DOCK_EXE), "#!/bin/sh\n# efny-dock, old\n");
        let before = tree_files(&s.dest());
        failing_dock_copy(&s);
        let out = s.stage(keys);
        refused(
            &out,
            1,
            &format!(
                "copying efny-dock to {} failed; {} was left as it was",
                s.sys(DOCK_NEW),
                s.sys(EFNY_DOCK_EXE)
            ),
        );
        assert_eq!(tree_files(&s.dest()), before, "{keys:?}");
        assert!(s.builds_left().is_empty());
    }
}

#[test]
fn a_failed_live_dock_copy_runs_nothing_after_it() {
    let s = Scratch::new("dock-copy-live");
    s.old_install(false, false);
    s.stub_case(
        "sudo",
        "case \"$*\" in 'install '*.efny-dock.new) exit 1 ;; esac",
    );
    let out = s.live(&["install"]);
    refused(&out, 1, "copying efny-dock to ");
    let calls = s.calls();
    assert!(
        calls.ends_with(&format!("sudo rm -f {}\n", s.sys(DOCK_NEW))),
        "the staged copy is removed, and nothing follows\n{calls}"
    );
    assert!(!calls.contains("systemctl"), "{calls}");
    assert!(!calls.contains(SHARE), "{calls}");
    assert_eq!(
        read(&std::path::Path::new(&s.ext()).join("stale.js")),
        "// old\n"
    );
}

#[test]
fn a_directory_at_the_docks_path_is_refused_and_left_as_it_was() {
    let s = Scratch::new("dock-dir");
    s.old_install(true, false);
    write(&s.staged(EFNY_DOCK_EXE).join("inside"), "someone's\n");
    let before = tree_files(&s.dest());
    let out = s.stage(&["install"]);
    refused(
        &out,
        1,
        &format!(
            "moving the new efny-dock into {} failed; it was left as it was",
            s.sys(EFNY_DOCK_EXE)
        ),
    );
    assert_eq!(tree_files(&s.dest()), before);
    assert!(!s.staged(DOCK_NEW).exists());
}

#[test]
fn uninstall_removes_the_dock_and_only_it_and_again_is_harmless() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("dock-un-{shell}"));
        write(&s.staged(OTHER), "not ours\n");
        ok(&s.stage_in(shell, &["install"]));
        write(&s.staged(DOCK_NEW), "partial\n");
        for _ in 0..2 {
            let out = ok(&s.stage_in(shell, &["uninstall"]));
            assert!(
                out.contains(&format!(
                    "+ rm -f {} {}\n",
                    s.staged(EFNY_DOCK_EXE).display(),
                    s.staged(DOCK_NEW).display()
                )),
                "{shell}\n{out}"
            );
            assert!(!s.staged(EFNY_DOCK_EXE).exists(), "{shell}");
            assert!(!s.staged(DOCK_NEW).exists(), "{shell}");
            assert_eq!(names(&s.staged("/usr/local/bin")), ["other"], "{shell}");
        }
    }
}

#[test]
fn uninstall_without_a_dock_removes_the_rest() {
    // The old layout predates the dock.
    let s = Scratch::new("dock-un-absent");
    s.old_install(true, true);
    ok(&s.stage(&["uninstall"]));
    assert!(!s.staged(SNAKE_EXE).exists());
    assert!(!s.staged(CABBIE_EXE).exists());
    assert!(!s.staged_ext().exists());
}

#[test]
fn live_uninstall_removes_the_dock_after_the_extension_is_disabled() {
    let s = Scratch::new("dock-un-live");
    s.old_install(false, false);
    ok(&s.live(&["uninstall"]));
    let calls = s.calls();
    in_order(
        &calls,
        &[
            "gnome-extensions disable snake@escapefromny\n",
            &format!("sudo rm -f {}\n", s.sys(SNAKE_EXE)),
            &format!("sudo rm -f {} {}\n", s.sys(EFNY_DOCK_EXE), s.sys(DOCK_NEW)),
        ],
    );
}

#[test]
fn dry_runs_print_the_dock_steps_and_change_nothing() {
    let s = Scratch::new("dock-dry");
    ok(&s.stage(&["install"]));
    let before = tree_files(&s.dest());
    let out = ok(&s.stage(&["install", "--dry-run"]));
    let cache = s.home().join(".cache/escapefromny").display().to_string();
    let (exe, new) = (s.staged(EFNY_DOCK_EXE), s.staged(DOCK_NEW));
    let (exe, new) = (exe.display(), new.display());
    assert!(
        out.contains(&format!(
            "# replace {} with the one built in {cache}/build.XXXXXX\n\
             + rm -f {new}\n\
             + install -D -m 0755 {cache}/build.XXXXXX/cargo/release/efny-dock {new}\n\
             + mv -fT {new} {exe}\n",
            s.sys(EFNY_DOCK_EXE)
        )),
        "{out}"
    );
    let out = ok(&s.stage(&["uninstall", "--dry-run"]));
    assert!(out.contains(&format!("+ rm -f {exe} {new}\n")), "{out}");
    assert_eq!(tree_files(&s.dest()), before);
    assert_eq!(
        s.builds().matches("cargo build").count(),
        1,
        "only the real install built"
    );
}

#[test]
fn destdir_slash_is_refused_before_the_dock_is_touched() {
    let s = Scratch::new("dock-destdir-root");
    write_exec(&s.live_path(EFNY_DOCK_EXE), "#!/bin/sh\n# live dock\n");
    for args in [&["install"][..], &["uninstall"]] {
        let out = run(s.command("sh", args, false).env("DESTDIR", "/"));
        refused(&out, 1, "is the live system");
        assert_eq!(
            read(&s.live_path(EFNY_DOCK_EXE)),
            "#!/bin/sh\n# live dock\n"
        );
    }
    assert_eq!(s.calls(), "");
    assert_eq!(s.builds(), "");
}
