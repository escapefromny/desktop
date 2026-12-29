//! Hauk, the library GNOME Shell loads: always built and installed, by
//! staging it beside the old one and renaming it over it, as writing into
//! the one the running shell has mapped would end the session; uninstall
//! removes it and what directories it leaves empty.

mod support;

use std::fs;
use std::os::unix::fs::MetadataExt;

use support::*;

#[test]
fn every_install_has_it_and_an_upgrade_never_writes_into_the_old_one() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("hauk-{shell}"));
        ok(&s.stage_in(shell, &["install"]));
        let so = s.staged(HAUK_SO);
        assert_eq!(read(&so), "hauk built\n", "{shell}");
        assert_eq!(mode(&so), 0o644);

        // The running shell holds the inode it loaded.
        let held = s.dir.join("loaded");
        fs::hard_link(&so, &held).unwrap();
        let before = fs::metadata(&so).unwrap().ino();
        s.set_bin("libhauk.so", "hauk v2\n");
        write(&s.staged(HAUK_NEW), "partial\n");
        ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
        assert_eq!(read(&so), "hauk v2\n", "{shell}");
        assert_ne!(fs::metadata(&so).unwrap().ino(), before);
        assert_eq!(read(&held), "hauk built\n", "{shell}");
        assert_eq!(
            names(&s.staged(HAUK_DIR)),
            ["libhauk.so"],
            "nothing else for GIO to load"
        );
    }
}

#[test]
fn the_extension_looks_where_it_is_installed() {
    let source = read(&repo_root().join("extension/src/hauk/index.ts"));
    assert!(source.contains(&format!("const DIR = '{HAUK_DIR}';")));
    assert!(asset("install.sh").contains(&format!("\nHAUK_SO={HAUK_SO}\n")));
}

#[test]
fn a_failed_copy_or_rename_leaves_the_old_one() {
    for (step, said) in [
        ("install", "copying libhauk.so to "),
        ("mv", "moving the new libhauk.so into "),
    ] {
        let s = Scratch::new(&format!("hauk-fail-{step}"));
        ok(&s.stage(&["install"]));
        s.set_bin("libhauk.so", "hauk v2\n");
        s.stub(
            step,
            &format!("#!/bin/sh\ncase \"$*\" in *.libhauk.so.new*) exit 1 ;; esac\nexec /usr/bin/{step} \"$@\"\n"),
        );
        refused(&s.stage(&["install"]), 1, said);
        assert_eq!(read(&s.staged(HAUK_SO)), "hauk built\n", "{step}");
        assert!(!s.staged(HAUK_NEW).exists(), "{step}");
    }
}

#[test]
fn a_build_without_it_changes_nothing() {
    let s = Scratch::new("hauk-none");
    s.stub(
        "cp",
        "#!/bin/sh\ncase \"$*\" in *libhauk.so*) : >\"${2%/*}/skipped\"; exec /usr/bin/ln -s /nowhere \"$2\" ;; esac\nexec /usr/bin/cp \"$@\"\n",
    );
    s.stub(
        "chmod",
        "#!/bin/sh\ncase \"$*\" in *libhauk.so*) exit 0 ;; esac\nexec /usr/bin/chmod \"$@\"\n",
    );
    refused(&s.stage(&["install"]), 1, "libhauk.so; nothing was changed");
    assert!(!s.dest().exists());
}

#[test]
fn uninstall_removes_it_and_its_empty_directories() {
    for (args, left) in [
        (&["install"][..], false),
        (&["install", "--with-gtk4-menus"], true),
    ] {
        let s = Scratch::new("hauk-un");
        ok(&s.stage(args));
        write(&s.staged(HAUK_NEW), "partial\n");
        let before = tree_files(&s.dest());
        let out = ok(&s.stage(&["uninstall", "--dry-run"]));
        assert!(
            out.contains(&format!(
                "+ rm -f {} {}\n",
                s.staged(HAUK_SO).display(),
                s.staged(HAUK_NEW).display()
            )),
            "{out}"
        );
        assert_eq!(tree_files(&s.dest()), before);
        for _ in 0..2 {
            ok(&s.stage(&["uninstall"]));
            assert!(
                !s.staged("/usr/local/lib/escapefromny").exists(),
                "with the GTK 4 menus: {left}"
            );
        }
    }
    let s = Scratch::new("hauk-un-other");
    ok(&s.stage(&["install"]));
    write(&s.staged(HAUK_DIR).join("other"), "not ours\n");
    ok(&s.stage(&["uninstall"]));
    assert_eq!(names(&s.staged(HAUK_DIR)), ["other"]);
}
