//! The GTK 4 menus option (P2-6), installing: --with-gtk4-menus installs
//! the GIO module and the user's environment.d file that names its
//! directory, and neither option keeps what is there, as for the Mac keys
//! (MR-14). Removal is in gtk4_remove.rs. Nothing here touches the
//! machine (see support/mod.rs).

mod support;

use std::fs;

use support::gtk4::*;
use support::stubs::GTK4_BUILT;
use support::*;

#[test]
fn a_plain_install_adds_nothing_of_the_gtk4_menus() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("gtk4-plain-{shell}"));
        let out = ok(&s.stage_in(shell, &["install"]));
        assert!(out.contains(LEFT_OUT), "{shell}\n{out}");
        assert!(!out.contains(TAKES_EFFECT), "{shell}\n{out}");
        assert_eq!(staged(&s), [false, false], "{shell}");
        assert!(!s.staged(GTK4_DIR).exists(), "{shell}");
        assert!(!s.staged_gtk4_env().parent().unwrap().exists(), "{shell}");
        assert!(
            !s.builds().contains("gtk4-menus"),
            "{shell}\n{}",
            s.builds()
        );

        ok(&s.live_in(shell, &["install"]));
        assert!(!s.calls().contains("gio-modules"), "{shell}\n{}", s.calls());
        assert!(!s.home().join(".config").exists(), "{shell}");
    }
}

#[test]
fn with_gtk4_menus_stages_exactly_the_module_and_the_env_file() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("gtk4-with-{shell}"));
        ok(&s.stage_in(shell, &["install"]));
        let before = tree(&s);
        let out = ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
        assert!(out.contains(INSTALL), "{shell}\n{out}");
        assert!(out.contains(TAKES_EFFECT), "{shell}\n{out}");
        assert!(
            s.builds().contains(
                "-p escapefromny -p efny-dock -p efny-menubar -p efny-settings -p hauk -p gtk4-menus\n"
            ),
            "{shell}\n{}",
            s.builds()
        );
        let mut after = tree(&s);
        let so = after.remove(&s.sys(GTK4_SO)[1..]).expect("the module");
        let env = after.remove(&s.gtk4_env()[1..]).expect("the env file");
        assert_eq!(after, before, "{shell}: nothing else changed");
        assert_eq!(so, GTK4_BUILT, "{shell}");
        assert_eq!(env, s.gtk4_conf(), "{shell}");
        // Always the prepending line, even with nothing else setting the
        // variable (where it gives the directory alone).
        assert_eq!(
            env,
            format!(
                "GIO_EXTRA_MODULES={}/usr/local/lib/escapefromny/gio-modules${{GIO_EXTRA_MODULES:+:$GIO_EXTRA_MODULES}}\n",
                s.dir.join("root").display()
            )
        );
        assert_eq!(mode(&s.staged(GTK4_SO)), 0o644, "{shell}");
        assert_eq!(mode(&s.staged_gtk4_env()), 0o644, "{shell}");
        // The directory holds the module alone: no giomodule.cache.
        assert_eq!(names(&s.staged(GTK4_DIR)), [GTK4_LIB], "{shell}");
        assert_eq!(
            names(s.staged_gtk4_env().parent().unwrap()),
            ["60-escapefromny-gtk4-menus.conf"],
            "{shell}: no .new left behind"
        );
        assert!(s.builds_left().is_empty(), "{shell}");
    }
}

#[test]
fn live_the_module_goes_in_with_sudo_and_the_env_file_without() {
    let s = Scratch::new("gtk4-live");
    let out = ok(&s.live(&["install", "--with-gtk4-menus"]));
    assert!(out.contains(TAKES_EFFECT), "{out}");
    let calls = s.calls();
    assert!(
        calls.contains(&format!(
            "sudo install -D -m 0644 {}/.cache/escapefromny/build.",
            s.home().display()
        )) && calls.contains(&format!("/cargo/release/{GTK4_LIB} {}\n", s.sys(GTK4_SO))),
        "{calls}"
    );
    assert!(
        !calls.contains("environment.d"),
        "no sudo for the user's file\n{calls}"
    );
    assert_eq!(read(&s.home().join(GTK4_ENV)), s.gtk4_conf());
    // Nothing runs on the session for it: it takes effect at a login.
    assert!(!calls.contains("import-environment"), "{calls}");
    assert!(!calls.contains("set-environment"), "{calls}");
}

#[test]
fn neither_option_upgrades_an_earlier_install() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("gtk4-keep-{shell}"));
        ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
        write(&s.staged(GTK4_SO), "old module\n");
        let out = ok(&s.stage_in(shell, &["install"]));
        assert!(out.contains(UPGRADED), "{shell}\n{out}");
        assert!(out.contains(TAKES_EFFECT), "{shell}\n{out}");
        assert!(
            last_cargo(&s).ends_with(
                " -p escapefromny -p efny-dock -p efny-menubar -p efny-settings -p hauk -p gtk4-menus"
            ),
            "{shell}\n{}",
            s.builds()
        );
        assert_eq!(read(&s.staged(GTK4_SO)), GTK4_BUILT, "{shell}");
        assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf(), "{shell}");
    }
}

#[test]
fn the_env_file_alone_counts_as_installed() {
    // Either form, as written: upgraded, the module put back, and the
    // plain line of an earlier install replaced by the prepending one.
    // (The module alone is the option turned off: gtk4_off.rs.)
    for plain in [true, false] {
        let s = Scratch::new("gtk4-only-env");
        let conf = if plain {
            s.gtk4_conf_plain()
        } else {
            s.gtk4_conf()
        };
        write(&s.staged_gtk4_env(), &conf);
        let out = ok(&s.stage(&["install"]));
        assert!(out.contains(UPGRADED), "{plain}\n{out}");
        assert!(out.contains(TAKES_EFFECT), "{plain}\n{out}");
        assert_eq!(read(&s.staged(GTK4_SO)), GTK4_BUILT);
        assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf(), "{plain}");
    }
    // An env file that is not the installer's does not count.
    let s = Scratch::new("gtk4-only-theirs");
    write(&s.staged_gtk4_env(), "GIO_EXTRA_MODULES=/elsewhere\n");
    let out = ok(&s.stage(&["install"]));
    assert!(out.contains(LEFT_OUT), "{out}");
    assert_eq!(read(&s.staged_gtk4_env()), "GIO_EXTRA_MODULES=/elsewhere\n");
    assert!(!s.staged(GTK4_SO).exists());
}

#[test]
fn a_failed_build_of_the_module_changes_nothing() {
    let s = Scratch::new("gtk4-nobuild");
    fs::remove_file(s.dir.join("bins").join(GTK4_LIB)).unwrap();
    let out = s.stage(&["install", "--with-gtk4-menus"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(!s.dest().exists(), "{}", stdout(&out));
    assert!(s.builds_left().is_empty());
    // A build that succeeds but makes no module is refused too.
    s.stub(
        "cargo",
        &format!(
            "#!/bin/sh\nt=\nwhile [ $# -gt 0 ]; do case $1 in --target-dir) t=$2; shift ;; esac; shift; done\n\
             mkdir -p \"$t/release\" && for b in snake efny-dock efny-menubar efny-settings libhauk.so; do cp '{}'/$b \"$t/release/$b\" && chmod 0755 \"$t/release/$b\" || exit 1; done\n",
            s.dir.join("bins").display()
        ),
    );
    let out = s.stage(&["install", "--with-gtk4-menus"]);
    refused(
        &out,
        1,
        "/cargo/release/libefnygtk4menus.so; nothing was changed",
    );
    assert!(!s.dest().exists(), "{}", stdout(&out));
    assert!(s.builds_left().is_empty());
}
