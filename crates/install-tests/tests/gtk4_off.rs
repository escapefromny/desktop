//! The GTK 4 menus option turned off by hand (RB-3): the module there
//! without the env file as written, as the TTY recovery in
//! install/README.md leaves it. A plain install keeps it off and leaves
//! the module as it is; --with-gtk4-menus turns it back on, and both
//! removals remove the module. Nothing here touches the machine (see
//! support/mod.rs).

mod support;

use std::fs;

use support::gtk4::*;
use support::stubs::GTK4_BUILT;
use support::*;

/// An install with the option, then the module marked (so an upgrade
/// would show) and the env file removed, as the recovery does.
fn turned_off(shell: &str, tag: &str) -> Scratch {
    let s = Scratch::new(&format!("{tag}-{shell}"));
    ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
    write(&s.staged(GTK4_SO), "old module\n");
    fs::remove_file(s.staged_gtk4_env()).unwrap();
    s
}

/// Asserts a plain install's output and files left the option off.
fn stayed_off(s: &Scratch, out: &str, said: &str, what: &str) {
    assert!(out.contains(said), "{what}\n{out}");
    assert!(
        !out.contains(UPGRADED) && !out.contains(LEFT_OUT),
        "{what}\n{out}"
    );
    assert!(!out.contains(TAKES_EFFECT), "{what}\n{out}");
    assert!(!out.contains(GONE), "{what}\n{out}");
    assert!(
        !out.contains(GTK4_LIB),
        "{what}: no step on the module\n{out}"
    );
    assert_eq!(
        read(&s.staged(GTK4_SO)),
        "old module\n",
        "{what}: left as it is"
    );
    assert!(
        last_cargo(s)
            .ends_with(" -p escapefromny -p efny-dock -p efny-menubar -p efny-settings -p hauk"),
        "{what}\n{}",
        s.builds()
    );
}

#[test]
fn a_plain_install_keeps_a_removed_env_file_removed() {
    for shell in SHELLS {
        let s = turned_off(shell, "gtk4-off");
        for round in ["first", "second"] {
            let what = format!("{shell} {round}");
            let out = ok(&s.stage_in(shell, &["install"]));
            stayed_off(&s, &out, OFF_NO_ENV, &what);
            assert!(!s.staged_gtk4_env().exists(), "{what}");
            assert!(
                !s.staged_gtk4_env().with_extension("conf.new").exists(),
                "{what}"
            );
        }
        // --with-gtk4-menus turns it back on: module and env file.
        let out = ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
        assert!(out.contains(INSTALL), "{shell}\n{out}");
        assert!(out.contains(TAKES_EFFECT), "{shell}\n{out}");
        assert_eq!(read(&s.staged(GTK4_SO)), GTK4_BUILT, "{shell}");
        assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf(), "{shell}");
        // And from then on a plain install upgrades it again.
        let out = ok(&s.stage_in(shell, &["install"]));
        assert!(out.contains(UPGRADED), "{shell}\n{out}");
    }
}

#[test]
fn a_plain_install_keeps_a_changed_env_file_beside_the_module() {
    let s = Scratch::new("gtk4-off-changed");
    ok(&s.stage(&["install", "--with-gtk4-menus"]));
    write(&s.staged(GTK4_SO), "old module\n");
    let mine = format!("# off for now\n# {}", s.gtk4_conf());
    write(&s.staged_gtk4_env(), &mine);
    let out = ok(&s.stage(&["install"]));
    stayed_off(&s, &out, OFF_CHANGED_ENV, "changed");
    assert!(!out.contains("replaced: "), "{out}");
    assert_eq!(read(&s.staged_gtk4_env()), mine);
    // Asked for again, the file is replaced, and that is said.
    let out = ok(&s.stage(&["install", "--with-gtk4-menus"]));
    assert!(
        out.contains(&format!("replaced: {}", s.gtk4_env())),
        "{out}"
    );
    assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf());
}

#[test]
fn both_removals_remove_a_turned_off_module() {
    for shell in SHELLS {
        for removal in REMOVALS {
            let what = format!("{shell} {removal:?}");
            let s = turned_off(shell, "gtk4-off-rm");
            let out = ok(&s.stage_in(shell, removal));
            let said = if removal[0] == "uninstall" {
                "# GTK 4 menus: installed, so removed too\n"
            } else {
                REMOVE
            };
            assert!(out.contains(said), "{what}\n{out}");
            assert!(
                out.contains(&format!("absent: {}\n", s.gtk4_env())),
                "{what}\n{out}"
            );
            assert!(out.contains(GONE), "{what}\n{out}");
            assert_eq!(staged(&s), [false, false], "{what}");
            assert!(!s.staged(GTK4_DIR).exists(), "{what}");
        }
    }
}

#[test]
fn turned_off_dry_and_live_runs_take_no_step_on_it() {
    let s = turned_off("sh", "gtk4-off-dry");
    let before = tree(&s);
    let out = ok(&s.stage(&["install", "--dry-run"]));
    assert!(out.contains(OFF_NO_ENV), "{out}");
    assert!(!out.contains("environment.d"), "{out}");
    assert!(!out.contains(GTK4_LIB), "{out}");
    assert_eq!(tree(&s), before);

    // Live: no sudo step on the module, and no env file written.
    let s = Scratch::new("gtk4-off-live");
    write(&s.live_path(GTK4_SO), "old module\n");
    let out = ok(&s.live(&["install"]));
    assert!(out.contains(OFF_NO_ENV), "{out}");
    assert!(!s.calls().contains("gio-modules"), "{}", s.calls());
    assert!(!s.home().join(GTK4_ENV).exists());
    assert_eq!(read(&s.live_path(GTK4_SO)), "old module\n");
}
