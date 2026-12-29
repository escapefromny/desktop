//! The GTK 4 menus option (P2-6), removing: --without-gtk4-menus and
//! uninstall remove exactly what install added, keep an env file someone
//! changed, and keep directories that hold more. Nothing here touches the
//! machine (see support/mod.rs).

mod support;

use support::gtk4::*;
use support::*;

#[test]
fn removal_removes_exactly_what_was_installed() {
    for shell in SHELLS {
        for removal in REMOVALS {
            let what = format!("{shell} {removal:?}");
            let s = Scratch::new(&format!("gtk4-rm-{shell}"));
            ok(&s.stage_in(shell, &["install"]));
            let plain = tree(&s);
            ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
            let out = ok(&s.stage_in(shell, removal));
            let said = if removal[0] == "uninstall" {
                "# GTK 4 menus: installed, so removed too\n"
            } else {
                REMOVE
            };
            assert!(out.contains(said), "{what}\n{out}");
            assert!(out.contains(GONE), "{what}\n{out}");
            in_order(
                &out,
                &[
                    &format!("+ rm -f {}\n", s.staged_gtk4_env().display()),
                    &format!("+ rm -f {}\n", s.staged(GTK4_SO).display()),
                    &format!("+ rmdir {}\n", s.staged(GTK4_DIR).display()),
                ],
            );
            assert_eq!(staged(&s), [false, false], "{what}");
            assert!(!s.staged(GTK4_DIR).exists(), "{what}");
            // Hauk's is there too, until it goes as well.
            let ours = s.staged("/usr/local/lib/escapefromny");
            assert_eq!(ours.exists(), removal[0] == "install", "{what}");
            // The user's environment.d directory is theirs: it stays.
            assert!(s.staged_gtk4_env().parent().unwrap().is_dir(), "{what}");
            if removal[0] == "install" {
                assert_eq!(tree(&s), plain, "{what}");
                assert!(
                    last_cargo(&s).ends_with(
                        " -p escapefromny -p efny-dock -p efny-menubar -p efny-settings -p hauk"
                    ),
                    "{what}\n{}",
                    s.builds()
                );
                assert!(!out.contains(TAKES_EFFECT), "{what}\n{out}");
            }
        }
    }
    // Live: the module with sudo, the user's file without.
    let s = Scratch::new("gtk4-rm-live");
    write(&s.live_path(GTK4_SO), "module\n");
    // The plain line of an earlier install is the installer's too.
    write(&s.home().join(GTK4_ENV), &s.gtk4_conf_plain());
    ok(&s.live(&["install", "--without-gtk4-menus"]));
    assert!(
        s.calls()
            .contains(&format!("sudo rm -f {}\n", s.sys(GTK4_SO))),
        "{}",
        s.calls()
    );
    assert!(!s.calls().contains("environment.d"), "{}", s.calls());
    assert!(!s.home().join(GTK4_ENV).exists());
}

#[test]
fn removal_without_an_install_removes_nothing() {
    let s = Scratch::new("gtk4-rm-none");
    let out = ok(&s.stage(&["install", "--without-gtk4-menus"]));
    assert!(
        out.contains("# GTK 4 menus: not installed, and left out (--without-gtk4-menus)\n"),
        "{out}"
    );
    assert!(!out.contains("GTK 4 menus module is gone"), "{out}");
    let out = ok(&s.stage(&["uninstall"]));
    assert!(out.contains("# GTK 4 menus: not installed\n"), "{out}");
    assert!(!out.contains("gio-modules"), "{out}");
}

#[test]
fn a_changed_env_file_is_kept_and_reported() {
    for shell in SHELLS {
        for removal in REMOVALS {
            let what = format!("{shell} {removal:?}");
            let s = Scratch::new(&format!("gtk4-kept-{shell}"));
            ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
            let mine = format!("{}# mine\n", s.gtk4_conf());
            write(&s.staged_gtk4_env(), &mine);
            let out = ok(&s.stage_in(shell, removal));
            assert!(
                out.contains(&format!(
                    "kept: {} differs from what this installer writes; remove it by hand",
                    s.gtk4_env()
                )),
                "{what}\n{out}"
            );
            assert_eq!(read(&s.staged_gtk4_env()), mine, "{what}");
            assert!(!s.staged(GTK4_SO).exists(), "{what}");

            // What was kept does not bring the option back.
            let out = ok(&s.stage_in(shell, &["install"]));
            assert!(out.contains(LEFT_OUT), "{what}\n{out}");
            assert_eq!(read(&s.staged_gtk4_env()), mine, "{what}");
            assert!(!s.staged(GTK4_SO).exists(), "{what}");

            // Asking for it again replaces the file, and says so.
            let out = ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
            assert!(
                out.contains(&format!(
                    "replaced: {}, which differed from what this installer writes\n",
                    s.gtk4_env()
                )),
                "{what}\n{out}"
            );
            assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf(), "{what}");
        }
    }
}

#[test]
fn a_module_directory_holding_more_is_kept() {
    for removal in REMOVALS {
        let s = Scratch::new("gtk4-dir-more");
        ok(&s.stage(&["install", "--with-gtk4-menus"]));
        write(&s.staged(&format!("{GTK4_DIR}/giomodule.cache")), "x\n");
        let out = ok(&s.stage(removal));
        assert!(
            out.contains(&format!(
                "kept: {} holds more than EscapeFromNY's GTK 4 menus module\n",
                s.sys(GTK4_DIR)
            )),
            "{removal:?}\n{out}"
        );
        assert_eq!(
            names(&s.staged(GTK4_DIR)),
            ["giomodule.cache"],
            "{removal:?}"
        );
        assert!(!s.staged_gtk4_env().exists(), "{removal:?}");
    }
    // Something else beside gio-modules/: that directory goes, its parent stays.
    let s = Scratch::new("gtk4-parent-more");
    ok(&s.stage(&["install", "--with-gtk4-menus"]));
    write(&s.staged("/usr/local/lib/escapefromny/other"), "x\n");
    let out = ok(&s.stage(&["uninstall"]));
    assert!(!s.staged(GTK4_DIR).exists(), "{out}");
    assert!(
        out.contains("kept: ") && out.contains("/usr/local/lib/escapefromny holds more"),
        "{out}"
    );
    assert_eq!(names(&s.staged("/usr/local/lib/escapefromny")), ["other"]);
}
