//! The settings app, efny-settings, and its XDG desktop entry: built with
//! snake from this checkout, staged beside the old binary and renamed over
//! it so a running instance keeps its inode; failed builds or copies leave
//! everything after it untouched; uninstall removes binary, staged copy and
//! desktop entry. Nothing here touches the machine (see support/mod.rs).

mod support;

use std::fs;
use std::os::unix::fs::MetadataExt;

use support::*;

const OTHER_BIN: &str = "/usr/local/bin/other";
const OTHER_DESKTOP: &str = "/usr/local/share/applications/other.desktop";

fn strip_prior(s: &Scratch, mut files: Vec<(String, String)>) -> Vec<(String, String)> {
    let dock = s.sys(EFNY_DOCK_EXE)[1..].to_owned();
    let bar = s.sys(EFNY_MENUBAR_EXE)[1..].to_owned();
    files.retain(|(p, _)| p != &dock && p != &bar);
    files
}

#[test]
fn every_install_stages_settings_and_its_desktop_entry() {
    let desktop_src = asset("org.escapefromny.Settings.desktop");
    for shell in SHELLS {
        for args in [
            &["install"][..],
            &["install", "--with-keys"],
            &["install", "--without-keys"],
            &["install", "--with-gtk4-menus"],
            &["install", "--without-gtk4-menus"],
        ] {
            let s = Scratch::new(&format!("settings-opts-{shell}"));
            let out = ok(&s.stage_in(shell, args));
            let (exe, desktop) = (s.staged(EFNY_SETTINGS_EXE), s.staged(SETTINGS_DESKTOP));
            assert_eq!(read(&exe), stubs::settings_bin("built"), "{shell} {args:?}");
            assert_eq!(mode(&exe), 0o755, "{shell} {args:?}");
            assert_eq!(mode(&s.staged(SNAKE_EXE)), mode(&exe), "as snake");
            assert!(!s.staged(SETTINGS_NEW).exists(), "{shell} {args:?}");
            assert_eq!(read(&desktop), desktop_src, "{shell} {args:?}");
            assert_eq!(mode(&desktop), 0o644, "{shell} {args:?}");
            for sz in SETTINGS_ICON_SIZES {
                let icon = s.staged(&settings_icon(sz));
                assert_eq!(
                    fs::read(&icon).unwrap(),
                    asset_bytes(&format!("icons/settings-{sz}.png"))
                );
                assert_eq!(mode(&icon), 0o644);
            }
            let msg = "\nA running efny-dock, efny-menubar or efny-settings goes on with the binary it started from; each runs the new one from its next start.\nGNOME Shell loads";
            assert!(out.contains(msg), "{shell}\n{out}");
            let cargo = s.builds();
            assert!(
                cargo
                    .lines()
                    .next()
                    .unwrap()
                    .contains(" -p escapefromny -p efny-dock -p efny-menubar -p efny-settings"),
                "{cargo}"
            );
        }
    }
}

#[test]
fn an_upgrade_renames_over_the_old_binary_and_replaces_leftover_staging() {
    let desktop_src = asset("org.escapefromny.Settings.desktop");
    for shell in SHELLS {
        let s = Scratch::new(&format!("settings-inode-{shell}"));
        ok(&s.stage_in(shell, &["install"]));
        let exe = s.staged(EFNY_SETTINGS_EXE);
        let held = s.dir.join("running-settings");
        fs::hard_link(&exe, &held).unwrap();
        let before = fs::metadata(&exe).unwrap().ino();
        s.set_bin("efny-settings", &stubs::settings_bin("v2"));
        write(&s.staged(SETTINGS_NEW), "partial\n");
        write(&s.staged(SETTINGS_DESKTOP), "stale\n");
        ok(&s.stage_in(shell, &["install"]));
        assert_eq!(read(&exe), stubs::settings_bin("v2"), "{shell}");
        assert_ne!(fs::metadata(&exe).unwrap().ino(), before, "{shell}");
        assert_eq!(read(&held), stubs::settings_bin("built"), "{shell}");
        assert_eq!(fs::metadata(&held).unwrap().ino(), before);
        assert_eq!(mode(&exe), 0o755);
        assert!(!s.staged(SETTINGS_NEW).exists(), "{shell}");
        assert_eq!(read(&s.staged(SETTINGS_DESKTOP)), desktop_src, "{shell}");
    }
}

#[test]
fn settings_reporting_another_version_is_refused_before_any_change() {
    for (bin, needle) in [
        (
            "#!/bin/sh\necho 'efny-settings 0.1.0'\n",
            "reports 'efny-settings 0.1.0', not 'efny-settings 0.2.0'; nothing was changed",
        ),
        (
            "#!/bin/sh\nexit 1\n",
            "/cargo/release/efny-settings --version failed; nothing was changed",
        ),
        (
            "#!/bin/sh\necho 'settings started'\n",
            "reports 'settings started', not 'efny-settings 0.2.0'",
        ),
    ] {
        let s = Scratch::new("settings-version");
        s.set_bin("efny-settings", bin);
        refused(&s.stage(&["install"]), 1, needle);
        assert!(!s.dest().exists(), "{needle}");
        assert!(s.builds_left().is_empty());
        assert_eq!(s.calls(), "");
    }
}

#[test]
fn a_failed_settings_build_changes_nothing() {
    let s = Scratch::new("settings-build-fail");
    s.old_install(true, true);
    let before = tree_files(&s.dest());
    s.stub(
        "cargo",
        "#!/bin/sh\ncase \"$*\" in *'-p efny-settings'*) echo 'error: could not compile `efny-settings`' >&2; exit 101 ;; esac\nexit 0\n",
    );
    let out = s.stage(&["install"]);
    assert_eq!(out.status.code(), Some(101), "{}", stderr(&out));
    assert!(stderr(&out).contains("could not compile `efny-settings`"));
    assert_eq!(tree_files(&s.dest()), before);
    assert!(s.builds_left().is_empty());
}

#[test]
fn a_failed_settings_copy_leaves_everything_as_it_was() {
    for keys in [&["install"][..], &["install", "--without-keys"]] {
        let s = Scratch::new("settings-copy-fail");
        s.old_install(true, true);
        write_exec(&s.staged(EFNY_SETTINGS_EXE), "#!/bin/sh\n# old\n");
        write(&s.staged(SETTINGS_DESKTOP), "# old desktop\n");
        let before = tree_files(&s.dest());
        s.stub(
            "install",
            "#!/bin/sh\ncase \"$*\" in *.efny-settings.new*) echo 'install: No space left on device' >&2; exit 1 ;; esac\nexec /usr/bin/install \"$@\"\n",
        );
        let msg = format!(
            "copying efny-settings to {} failed; {} was left as it was",
            s.sys(SETTINGS_NEW),
            s.sys(EFNY_SETTINGS_EXE)
        );
        refused(&s.stage(keys), 1, &msg);
        assert_eq!(strip_prior(&s, tree_files(&s.dest())), before, "{keys:?}");
        assert!(s.builds_left().is_empty());
    }
}

#[test]
fn a_failed_live_settings_copy_runs_nothing_after_it() {
    let s = Scratch::new("settings-copy-live");
    s.old_install(false, false);
    s.stub_case(
        "sudo",
        "case \"$*\" in 'install '*.efny-settings.new) exit 1 ;; esac",
    );
    refused(&s.live(&["install"]), 1, "copying efny-settings to ");
    let calls = s.calls();
    assert!(
        calls.ends_with(&format!("sudo rm -f {}\n", s.sys(SETTINGS_NEW))),
        "{calls}"
    );
    assert!(
        !calls.contains("systemctl") && !calls.contains(SHARE) && !calls.contains(SETTINGS_DESKTOP),
        "{calls}"
    );
    assert_eq!(
        read(&std::path::Path::new(&s.ext()).join("stale.js")),
        "// old\n"
    );
}

#[test]
fn a_directory_at_the_settings_path_is_refused_and_left_as_it_was() {
    let s = Scratch::new("settings-dir");
    s.old_install(true, false);
    write(&s.staged(EFNY_SETTINGS_EXE).join("inside"), "someone's\n");
    let before = tree_files(&s.dest());
    let msg = format!(
        "moving the new efny-settings into {} failed; it was left as it was",
        s.sys(EFNY_SETTINGS_EXE)
    );
    refused(&s.stage(&["install"]), 1, &msg);
    assert_eq!(strip_prior(&s, tree_files(&s.dest())), before);
    assert!(!s.staged(SETTINGS_NEW).exists());
}

#[test]
fn uninstall_removes_settings_and_its_desktop_entry_and_again_is_harmless() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("settings-un-{shell}"));
        write(&s.staged(OTHER_BIN), "not ours\n");
        write(&s.staged(OTHER_DESKTOP), "not ours\n");
        ok(&s.stage_in(shell, &["install"]));
        write(&s.staged(SETTINGS_NEW), "partial\n");
        let rm = format!(
            "+ rm -f {} {} {}\n",
            s.staged(EFNY_SETTINGS_EXE).display(),
            s.staged(SETTINGS_NEW).display(),
            s.staged(SETTINGS_DESKTOP).display()
        );
        for _ in 0..2 {
            let out = ok(&s.stage_in(shell, &["uninstall"]));
            assert!(out.contains(&rm), "{shell}\n{out}");
            assert!(!s.staged(EFNY_SETTINGS_EXE).exists(), "{shell}");
            assert!(!s.staged(SETTINGS_NEW).exists(), "{shell}");
            assert!(!s.staged(SETTINGS_DESKTOP).exists(), "{shell}");
            for sz in SETTINGS_ICON_SIZES {
                assert!(!s.staged(&settings_icon(sz)).exists(), "{shell} {sz}");
            }
            assert_eq!(names(&s.staged("/usr/local/bin")), ["other"], "{shell}");
            assert_eq!(
                names(&s.staged("/usr/local/share/applications")),
                ["other.desktop"],
                "{shell}"
            );
        }
    }
}

#[test]
fn uninstall_without_settings_and_live_uninstall_order() {
    let s = Scratch::new("settings-un-absent");
    s.old_install(true, true);
    ok(&s.stage(&["uninstall"]));
    assert!(
        !s.staged(SNAKE_EXE).exists() && !s.staged(CABBIE_EXE).exists() && !s.staged_ext().exists()
    );

    let s = Scratch::new("settings-un-live");
    s.old_install(false, false);
    ok(&s.live(&["uninstall"]));
    let rm = format!(
        "sudo rm -f {} {} {}\n",
        s.sys(EFNY_SETTINGS_EXE),
        s.sys(SETTINGS_NEW),
        s.sys(SETTINGS_DESKTOP)
    );
    in_order(
        &s.calls(),
        &[
            "gnome-extensions disable snake@escapefromny\n",
            &format!("sudo rm -f {}\n", s.sys(SNAKE_EXE)),
            &rm,
        ],
    );
}

#[test]
fn dry_runs_print_the_settings_steps_and_change_nothing() {
    let s = Scratch::new("settings-dry");
    ok(&s.stage(&["install"]));
    let before = tree_files(&s.dest());
    let out = ok(&s.stage(&["install", "--dry-run"]));
    let cache = s.home().join(".cache/escapefromny").display().to_string();
    let repo = s.repo().canonicalize().unwrap().display().to_string();
    let exe = s.staged(EFNY_SETTINGS_EXE).display().to_string();
    let new = s.staged(SETTINGS_NEW).display().to_string();
    let desktop = s.staged(SETTINGS_DESKTOP).display().to_string();
    let plan = format!(
        "# replace {} with the one built in {cache}/build.XXXXXX\n\
         + rm -f {new}\n\
         + install -D -m 0755 {cache}/build.XXXXXX/cargo/release/efny-settings {new}\n\
         + mv -fT {new} {exe}\n\
         + install -D -m 0644 {repo}/install/org.escapefromny.Settings.desktop {desktop}\n",
        s.sys(EFNY_SETTINGS_EXE)
    );
    assert!(out.contains(&plan), "{out}");
    let out = ok(&s.stage(&["uninstall", "--dry-run"]));
    assert!(
        out.contains(&format!("+ rm -f {exe} {new} {desktop}\n")),
        "{out}"
    );
    assert_eq!(tree_files(&s.dest()), before);
    assert_eq!(s.builds().matches("cargo build").count(), 1);
}

#[test]
fn destdir_slash_is_refused_before_settings_is_touched() {
    let s = Scratch::new("settings-destdir-root");
    write_exec(&s.live_path(EFNY_SETTINGS_EXE), "#!/bin/sh\n# live\n");
    write(&s.live_path(SETTINGS_DESKTOP), "# live desktop\n");
    for args in [&["install"][..], &["uninstall"]] {
        let out = run(s.command("sh", args, false).env("DESTDIR", "/"));
        refused(&out, 1, "is the live system");
        assert_eq!(read(&s.live_path(EFNY_SETTINGS_EXE)), "#!/bin/sh\n# live\n");
        assert_eq!(read(&s.live_path(SETTINGS_DESKTOP)), "# live desktop\n");
    }
    assert_eq!(s.calls(), "");
    assert_eq!(s.builds(), "");
}
