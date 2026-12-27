//! The GTK 4 menus option with the rest (P2-6): GIO_EXTRA_MODULES set in
//! another environment.d file, the option beside the keys option, and dry
//! runs. Nothing here touches the machine (see support/mod.rs).

mod support;

use support::gtk4::{TAKES_EFFECT, UPGRADED};
use support::*;

/// Someone else's GIO_EXTRA_MODULES.
const THEIRS: &str = "GIO_EXTRA_MODULES=/opt/theirs/gio\n";

#[test]
fn other_files_setting_the_variable_are_named_and_those_read_after_noted() {
    // Each of the five directories the generator reads. The line is the
    // prepending one whatever they hold; what they change is the output:
    // each file is named, and one read after ours (70-, 99-environment.conf,
    // /etc/environment's link) gets a note that it may replace our value.
    for (dir, name, after) in [
        ("user", "10-mine.conf", false),
        (ENVD_ETC, "50-theirs.conf", false),
        (ENVD_RUN, "20-runtime.conf", false),
        (ENVD_LOCAL, "70-local.conf", true),
        (ENVD_USR, "99-environment.conf", true),
    ] {
        let s = Scratch::new("gtk4-prepend");
        let file = if dir == "user" {
            s.staged_gtk4_env().with_file_name(name)
        } else {
            s.staged(&format!("{dir}/{name}"))
        };
        write(&file, &format!("# theirs\n{THEIRS}"));
        let out = ok(&s.stage(&["install", "--with-gtk4-menus"]));
        assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf(), "{name}");
        assert!(
            out.contains(&format!(
                "# GIO_EXTRA_MODULES is also set in {}: the module's directory goes in front of it\n",
                file.display()
            )),
            "{name}\n{out}"
        );
        let note = format!(
            "note: {} is read after 60-escapefromny-gtk4-menus.conf; unless it keeps the earlier value",
            file.display()
        );
        assert_eq!(out.contains(&note), after, "{name}\n{out}");
        assert_eq!(
            out.matches("GIO_EXTRA_MODULES is also set in").count(),
            1,
            "{name}\n{out}"
        );
        assert_eq!(read(&file), format!("# theirs\n{THEIRS}"), "{name}");

        // The prepending line is ours too: removal removes it.
        let out = ok(&s.stage(&["install", "--without-gtk4-menus"]));
        assert!(!s.staged_gtk4_env().exists(), "{name}\n{out}");
        assert!(file.is_file(), "{name}");
    }
}

#[test]
fn the_line_always_prepends_and_the_scan_only_names_files() {
    let s = Scratch::new("gtk4-follow");
    let theirs = s.staged(&format!("{ENVD_ETC}/50-theirs.conf"));
    let named = "GIO_EXTRA_MODULES is also set in";
    // A comment, another variable or a file that is not .conf sets nothing.
    write(&theirs, "# GIO_EXTRA_MODULES=/x\nMY_GIO_EXTRA_MODULES=/x\n");
    write(&s.staged(&format!("{ENVD_ETC}/README")), THEIRS);
    let out = ok(&s.stage(&["install", "--with-gtk4-menus"]));
    assert!(!out.contains(named), "{out}");
    // Prepending even with nothing else in a file: a value the session
    // gets another way (the manager's environment, pam_env) is kept.
    assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf());
    // Another file setting it (indented) is named; the line is the same.
    write(&theirs, &format!("  {THEIRS}"));
    let out = ok(&s.stage(&["install"]));
    assert!(out.contains(named), "{out}");
    assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf());
    std::fs::remove_file(&theirs).unwrap();
    let out = ok(&s.stage(&["install"]));
    assert!(!out.contains(named), "{out}");
    assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf());
}

#[test]
fn an_earlier_plain_line_is_upgraded_to_the_prepending_one() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("gtk4-plain-up-{shell}"));
        ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
        write(&s.staged_gtk4_env(), &s.gtk4_conf_plain());
        let out = ok(&s.stage_in(shell, &["install"]));
        assert!(out.contains(UPGRADED), "{shell}\n{out}");
        assert!(!out.contains("replaced: "), "{shell}: it is ours\n{out}");
        assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf(), "{shell}");
    }
}

#[test]
fn the_option_combines_with_the_keys_option() {
    let keys_in = |s: &Scratch| s.staged(CABBIE_EXE).exists();
    let gtk4_in = |s: &Scratch| s.staged(GTK4_SO).exists() && s.staged_gtk4_env().exists();
    for shell in SHELLS {
        let s = Scratch::new(&format!("gtk4-keys-{shell}"));
        ok(&s.stage_in(shell, &["install", "--with-gtk4-menus", "--with-keys"]));
        assert!(keys_in(&s) && gtk4_in(&s), "{shell}");
        assert!(
            s.builds()
                .contains("-p escapefromny -p efny-dock -p efny-menubar -p efny-settings -p cabbie -p gtk4-menus\n"),
            "{shell}\n{}",
            s.builds()
        );

        // Each option on its own; the other kept as installed.
        let out = ok(&s.stage_in(shell, &["install", "--without-keys"]));
        assert!(
            out.contains("# GTK 4 menus: installed, so upgraded"),
            "{out}"
        );
        assert!(!keys_in(&s) && gtk4_in(&s), "{shell}");
        let out = ok(&s.stage_in(shell, &["install", "--with-keys", "--without-gtk4-menus"]));
        assert!(out.contains("# Mac keys: install (--with-keys)\n"), "{out}");
        assert!(keys_in(&s) && !gtk4_in(&s), "{shell}");
        assert!(!s.staged(GTK4_SO).exists() && !s.staged_gtk4_env().exists());
        let out = ok(&s.stage_in(shell, &["install", "--without-keys", "--with-gtk4-menus"]));
        assert!(
            out.contains("# GTK 4 menus: install (--with-gtk4-menus)\n"),
            "{out}"
        );
        assert!(!keys_in(&s) && gtk4_in(&s), "{shell}");

        // Uninstall removes both.
        ok(&s.stage_in(shell, &["install", "--with-keys"]));
        let out = ok(&s.stage_in(shell, &["uninstall"]));
        assert!(
            out.contains("# Mac keys: installed, so removed too\n"),
            "{out}"
        );
        assert!(
            out.contains("# GTK 4 menus: installed, so removed too\n"),
            "{out}"
        );
        assert!(!keys_in(&s) && !s.staged(GTK4_SO).exists() && !s.staged_gtk4_env().exists());
    }
}

#[test]
fn dry_runs_print_every_step_and_change_nothing() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("gtk4-dry-{shell}"));
        let build = format!("{}/.cache/escapefromny/build.XXXXXX", s.home().display());
        let env = s.staged_gtk4_env().display().to_string();
        // Before any install: the install steps.
        let out = ok(&s.stage_in(shell, &["install", "--with-gtk4-menus", "--dry-run"]));
        in_order(
            &out,
            &[
                "# GTK 4 menus: install (--with-gtk4-menus)\n",
                "-p escapefromny -p efny-dock -p efny-menubar -p efny-settings -p gtk4-menus\n",
                &format!(
                    "+ install -D -m 0644 {build}/cargo/release/{GTK4_LIB} {}\n",
                    s.staged(GTK4_SO).display()
                ),
                &format!(
                    "+ printf '%s\\n' '{}' >{env}.new\n",
                    s.gtk4_conf().trim_end()
                ),
                &format!("+ mv {env}.new {env}\n"),
                "dry run: nothing was changed.\n",
            ],
        );
        assert!(!out.contains(TAKES_EFFECT), "{out}");
        assert!(!s.dest().exists(), "{shell}");
        assert_eq!((s.calls(), s.builds()), (String::new(), String::new()));
        assert!(!s.home().join(".cache").exists(), "{shell}");

        // After one: every removal step, and nothing changed.
        ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
        std::fs::remove_file(s.dir.join("build.log")).unwrap();
        let before = tree_files(&s.dest());
        for args in [
            &["install", "--without-gtk4-menus", "--dry-run"][..],
            &["uninstall", "--dry-run"],
        ] {
            let out = ok(&s.stage_in(shell, args));
            in_order(
                &out,
                &[
                    &format!("+ rm -f {env}\n"),
                    &format!("+ rm -f {}\n", s.staged(GTK4_SO).display()),
                    &format!("+ rmdir {}\n", s.staged(GTK4_DIR).display()),
                    &format!(
                        "+ rmdir {}\n",
                        s.staged("/usr/local/lib/escapefromny").display()
                    ),
                    "dry run: nothing was changed.\n",
                ],
            );
            assert_eq!(tree_files(&s.dest()), before, "{shell} {args:?}");
            assert_eq!(s.builds(), "", "{shell} {args:?}");
        }
        let out = ok(&s.stage_in(shell, &["install", "--dry-run"]));
        assert!(
            out.contains("# GTK 4 menus: installed, so upgraded"),
            "{out}"
        );
        assert!(out.contains(&format!("+ mv {env}.new {env}\n")), "{out}");
        assert_eq!(tree_files(&s.dest()), before, "{shell}");
    }
    // Live, the module's steps go through sudo.
    let s = Scratch::new("gtk4-dry-live");
    let out = ok(&s.live(&["install", "--with-gtk4-menus", "--dry-run"]));
    assert!(
        out.contains(&format!("{GTK4_LIB} {}\n", s.sys(GTK4_SO))),
        "{out}"
    );
    assert!(out.contains("+ sudo install -D -m 0644 "), "{out}");
    assert_eq!(s.calls(), "");
    assert!(!s.home().join(".config").exists());
}
