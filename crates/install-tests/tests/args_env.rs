//! install.sh's arguments and environment, and what it refuses before it
//! builds or changes anything. Nothing here touches the machine (see
//! support/mod.rs).

mod support;

use std::fs;

use support::*;

const USAGE: &str = "error: usage: sh install/install.sh install|uninstall [--dry-run] [--with-keys|--without-keys] [--with-gtk4-menus|--without-gtk4-menus]\n";

/// Nothing was built, staged or run.
fn untouched(s: &Scratch, what: &str) {
    assert_eq!(s.calls(), "", "{what}");
    assert_eq!(s.builds(), "", "{what}");
    assert!(!s.dest().exists(), "{what}");
    assert!(s.builds_left().is_empty(), "{what}");
}

#[test]
fn bad_arguments_are_refused_with_the_usage() {
    let s = Scratch::new("args");
    for args in [
        &[][..],
        &["frob"],
        &["install", "--now"],
        &["install", "--dry-run", "x"],
        &["install", "--dry-run", "--dry-run"],
        &["install", "--with-keys", "--without-keys"],
        &["install", "--with-keys", "--with-keys"],
        &["uninstall", "--with-keys"],
        &["uninstall", "--without-keys"],
        &["install", "--with-gtk4-menus", "--without-gtk4-menus"],
        &["install", "--without-gtk4-menus", "--with-gtk4-menus"],
        &["install", "--with-gtk4-menus", "--with-gtk4-menus"],
        &["install", "--without-gtk4-menus", "--without-gtk4-menus"],
        &[
            "install",
            "--with-gtk4-menus",
            "--with-keys",
            "--without-gtk4-menus",
        ],
        &["install", "--with-gtk4", "--with-gtk4-menu"],
        &["uninstall", "--with-gtk4-menus"],
        &["uninstall", "--without-gtk4-menus"],
        &["--dry-run", "install"],
    ] {
        let out = s.stage(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(stderr(&out), USAGE, "{args:?}");
        untouched(&s, &format!("{args:?}"));
    }
}

#[test]
fn options_come_in_any_order() {
    let s = Scratch::new("order");
    for args in [
        &["install", "--with-keys", "--dry-run"][..],
        &["install", "--dry-run", "--without-keys"],
        &["install", "--with-gtk4-menus", "--dry-run", "--with-keys"],
        &[
            "install",
            "--without-keys",
            "--without-gtk4-menus",
            "--dry-run",
        ],
        &["uninstall", "--dry-run"],
    ] {
        let out = ok(&s.stage(args));
        assert!(
            out.ends_with("dry run: nothing was changed.\n"),
            "{args:?}\n{out}"
        );
    }
    untouched(&s, "dry runs");
}

#[test]
fn a_relative_destdir_is_refused() {
    let s = Scratch::new("relative");
    let out = run(s
        .command("sh", &["install"], false)
        .env("DESTDIR", "relative/dir"));
    refused(&out, 1, "DESTDIR must be an absolute path: 'relative/dir'");
    untouched(&s, "relative");
}

#[test]
fn destdir_trailing_slashes_are_dropped() {
    let s = Scratch::new("slash");
    let dest = s.dest().display().to_string();
    for given in [format!("{dest}/"), format!("{dest}///")] {
        let out = ok(&run(s
            .command("sh", &["install", "--with-keys"], false)
            .env("DESTDIR", &given)));
        for path in [
            SNAKE_EXE,
            EFNY_DOCK_EXE,
            EFNY_MENUBAR_EXE,
            EFNY_SETTINGS_EXE,
            SETTINGS_DESKTOP,
            CABBIE_UNIT,
            QUIRKS,
        ] {
            assert!(
                out.contains(&format!(" {dest}{}\n", s.sys(path))),
                "{given}\n{out}"
            );
        }
        assert!(!out.contains("//"), "{given}\n{out}");
        assert!(s.staged(SNAKE_EXE).is_file(), "{given}");
        assert!(s.staged(EFNY_DOCK_EXE).is_file(), "{given}");
        assert!(s.staged(EFNY_MENUBAR_EXE).is_file(), "{given}");
        assert!(s.staged(EFNY_SETTINGS_EXE).is_file(), "{given}");
        assert!(s.staged(SETTINGS_DESKTOP).is_file(), "{given}");
        let out = ok(&run(s
            .command("sh", &["uninstall"], false)
            .env("DESTDIR", &given)));
        assert!(!out.contains("//"), "{given}\n{out}");
        assert!(!s.staged(SNAKE_EXE).exists(), "{given}\n{out}");
        assert!(!s.staged(EFNY_DOCK_EXE).exists(), "{given}\n{out}");
        assert!(!s.staged(EFNY_MENUBAR_EXE).exists(), "{given}\n{out}");
        assert!(!s.staged(EFNY_SETTINGS_EXE).exists(), "{given}\n{out}");
        assert!(!s.staged(SETTINGS_DESKTOP).exists(), "{given}\n{out}");
    }
    assert_eq!(s.calls(), "");
}

/// Commands that change files or the running system: the stubs on PATH
/// and the file tools the scripts use.
const CHANGERS: [&str; 18] = [
    "sudo",
    "systemctl",
    "udevadm",
    "modprobe",
    "gsettings",
    "gnome-extensions",
    "gjs",
    "cargo",
    "install",
    "cp",
    "mv",
    "rm",
    "rmdir",
    "mkdir",
    "chmod",
    "find",
    "mktemp",
    "update-initramfs",
];

#[test]
fn destdir_that_strips_to_the_root_is_refused_before_anything_runs() {
    let s = Scratch::new("root");
    for program in CHANGERS {
        s.stub_case(program, "exit 0");
    }
    for root in ["/", "//", "///"] {
        for action in ["install", "uninstall"] {
            for args in [&[action][..], &[action, "--dry-run"]] {
                let out = run(s.command("sh", args, false).env("DESTDIR", root));
                refused(
                    &out,
                    1,
                    &format!(
                        "error: DESTDIR={root} is the live system; leave DESTDIR unset to install or uninstall there\n"
                    ),
                );
                assert_eq!(stdout(&out), "", "{root} {args:?}");
                assert_eq!(s.calls(), "", "{root} {args:?}: nothing may run");
            }
        }
    }
    assert!(names(&s.dir.join("tmp")).is_empty(), "no temp file is made");
    untouched(&s, "DESTDIR=/");
}

#[test]
fn root_is_refused_unless_staging() {
    let s = Scratch::new("as-root");
    s.stub("id", "#!/bin/sh\necho 0\n");
    for args in [&["install"][..], &["install", "--dry-run"], &["uninstall"]] {
        refused(&s.live(args), 1, "run this as your own user, not as root");
    }
    untouched(&s, "root");
    ok(&s.stage(&["install"]));
    assert!(s.staged(SNAKE_EXE).is_file());
}

#[test]
fn home_must_be_absolute() {
    let s = Scratch::new("home");
    for home in [None, Some(""), Some("relative"), Some("/")] {
        let mut cmd = s.command("sh", &["install"], true);
        match home {
            None => cmd.env_remove("HOME"),
            Some(h) => cmd.env("HOME", h),
        };
        refused(&run(&mut cmd), 1, "HOME must be set to an absolute path");
    }
    untouched(&s, "HOME");
}

#[test]
fn a_binary_named_in_the_old_variables_is_refused() {
    // The installer builds every binary itself; installing a given one is
    // how another checkout's stale build got installed.
    let s = Scratch::new("old-vars");
    for var in ["CABBIE_BIN", "SNAKE_BIN"] {
        for value in ["", "/some/target/release/x"] {
            let out = run(s.command("sh", &["install"], true).env(var, value));
            refused(
                &out,
                1,
                &format!(
                    "{var} is set, but this installer builds every binary itself from this checkout"
                ),
            );
        }
    }
    untouched(&s, "old vars");
}

#[test]
fn snake_configs_dir_is_no_longer_read_and_says_so() {
    let s = Scratch::new("snake-configs");
    let out = ok(&run(s
        .command("sh", &["install"], true)
        .env("SNAKE_CONFIGS_DIR", "/nonexistent")));
    let configs = s.configs().canonicalize().unwrap();
    assert!(
        out.contains(&format!(
            "note: SNAKE_CONFIGS_DIR is no longer read; the data comes from {} (EFNY_CONFIGS_DIR names the checkout)\n",
            configs.display()
        )),
        "{out}"
    );
}

#[test]
fn an_exported_cdpath_does_not_move_the_script_away_from_its_own_directory() {
    // `just install` runs `sh install/install.sh`: a relative path, which
    // a plain `cd` would look up in CDPATH, printing where it went.
    for shell in SHELLS {
        let s = Scratch::new(&format!("cdpath-{shell}"));
        let decoy = s.dir.join("decoy");
        fs::create_dir_all(decoy.join("install/lib")).unwrap();
        for action in ["install", "uninstall"] {
            let script = std::path::Path::new("install/install.sh");
            let mut cmd = s.command_as(shell, script, &[action], true);
            let out = run(cmd.current_dir(s.repo()).env("CDPATH", &decoy));
            ok(&out);
            assert_eq!(
                s.staged(SNAKE_UNIT).exists(),
                action == "install",
                "{shell} {action}"
            );
        }
        assert_eq!(s.calls(), "", "{shell}");
    }
}
