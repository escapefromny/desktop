//! The keys tree: with the keys, install replaces /usr/share/escapefromny/keys
//! with the configs checkout's keys/ (its *.toml files only), after the
//! cabbie just built has checked it, and uninstall removes it. Nothing here
//! touches the machine (see support/mod.rs).

mod support;

use std::fs;
use std::path::Path;

use cabbie_config::SHIPPED_ROOT;
use support::repo::KEYS;
use support::*;

fn keys(s: &Scratch) -> std::path::PathBuf {
    s.staged(SHIPPED_ROOT)
}

#[test]
fn the_script_installs_to_the_root_cabbie_reads() {
    let script = asset("install.sh");
    assert!(script.contains("\nSHARE=/usr/share/escapefromny\n"));
    assert!(script.contains("\nKEYS=$SHARE/keys\n"));
    assert_eq!(SHIPPED_ROOT, format!("{SHARE}/keys"));
}

#[test]
fn install_copies_the_checked_toml_files_with_system_modes() {
    let s = Scratch::new("keys-copy");
    let src = s.configs().join("keys");
    write(&src.join("keymaps/.hidden.toml"), "# hidden\n");
    write(&src.join("keymaps/README"), "not toml\n");
    std::os::unix::fs::symlink("/etc/passwd", src.join("keymaps/link.toml")).unwrap();
    let out = ok(&s.stage(&["install", "--with-keys"]));
    assert_eq!(
        tree_files(&keys(&s)),
        pairs(&KEYS),
        "no FORMAT.md, dotfile, README or link"
    );
    for dir in ["", "/keymaps", "/modmaps"] {
        assert_eq!(
            mode(&keys(&s).join(dir.trim_start_matches('/'))),
            0o755,
            "{dir}"
        );
    }
    for (path, _) in KEYS {
        assert_eq!(mode(&keys(&s).join(path)), 0o644, "{path}");
    }
    let src = src.canonicalize().unwrap();
    assert!(
        out.contains(&format!("/cargo/release/cabbie check {}\n", src.display())),
        "{out}"
    );
    assert!(
        s.builds()
            .contains(&format!("cabbie check {}\n", src.display()))
    );
    assert_eq!(
        names(&s.staged(SHARE)),
        ["accels", "borders", "keys", "menus"]
    );
}

#[test]
fn reinstall_replaces_the_whole_tree() {
    let s = Scratch::new("keys-replace");
    ok(&s.stage(&["install", "--with-keys"]));
    write(&keys(&s).join("keymaps/99-stray.toml"), "# stray\n");
    fs::create_dir_all(s.staged(&format!("{SHARE}/.keys.new/keymaps"))).unwrap();
    let src = s.configs().join("keys");
    fs::remove_file(src.join("modmaps/10-b.toml")).unwrap();
    write(&src.join("modmaps/20-new.toml"), "# new\n");
    ok(&s.stage(&["install"]));
    let files: Vec<_> = tree_files(&keys(&s)).into_iter().map(|(p, _)| p).collect();
    assert_eq!(
        files,
        [
            "groups.toml",
            "keymaps/10-a.toml",
            "modmaps/20-new.toml",
            "settings.toml"
        ]
    );
    assert_eq!(
        names(&s.staged(SHARE)),
        ["accels", "borders", "keys", "menus"]
    );
}

#[test]
fn a_dry_run_leaves_an_installed_tree_as_it_is() {
    let s = Scratch::new("keys-dry");
    ok(&s.stage(&["install", "--with-keys"]));
    write(&s.configs().join("keys/settings.toml"), "# changed\n");
    let out = ok(&s.stage(&["install", "--dry-run"]));
    let (d, src) = (
        s.staged(SHARE).display().to_string(),
        s.configs().canonicalize().unwrap().join("keys"),
    );
    in_order(
        &out,
        &[
            &format!("+ cp -RP {} {d}/.keys.new\n", src.display()),
            &format!("+ find {d}/.keys.new ! -type d ! -type f -exec rm -f {{}} +\n"),
            &format!(
                "+ find {d}/.keys.new -type f ( ! -name *.toml -o -name .* ) -exec rm -f {{}} +\n"
            ),
            &format!("+ mv {d}/keys {d}/.keys.old\n"),
            &format!("+ mv {d}/.keys.new {d}/keys\n"),
        ],
    );
    assert_eq!(tree_files(&keys(&s)), pairs(&KEYS));
    let out = ok(&s.stage(&["uninstall", "--dry-run"]));
    assert!(out.contains(&format!("+ rm -rf {d}/keys\n")), "{out}");
    assert!(out.contains(&format!("+ rmdir {d}\n")), "{out}");
    assert_eq!(tree_files(&keys(&s)), pairs(&KEYS));
}

/// Asserts the run failed with `message` and nothing was installed.
fn refused_before_change(s: &Scratch, out: &std::process::Output, message: &str) {
    refused(out, 1, message);
    assert!(!s.dest().exists(), "refused before any change");
    assert!(s.builds_left().is_empty());
}

#[test]
fn a_missing_or_empty_keys_tree_is_refused_before_any_change() {
    let s = Scratch::new("keys-missing");
    let src = s.configs().join("keys");
    fs::remove_dir_all(&src).unwrap();
    for args in [
        &["install", "--with-keys"][..],
        &["install", "--with-keys", "--dry-run"],
    ] {
        let out = s.stage(args);
        refused_before_change(
            &s,
            &out,
            &format!(
                "error: no keys data at {}/keys",
                s.configs().canonicalize().unwrap().display()
            ),
        );
        assert_eq!(s.builds(), "", "refused before building");
    }
    write(&src.join("keymaps/README"), "not toml\n");
    let out = s.stage(&["install", "--with-keys"]);
    refused_before_change(&s, &out, "keys holds no .toml files; nothing was changed");
    // Without the keys, keys/ plays no part.
    ok(&s.stage(&["install"]));
}

#[test]
fn a_tree_the_built_cabbie_does_not_load_is_refused_before_any_change() {
    let s = Scratch::new("keys-bad");
    s.set_bin("cabbie", &stubs::cabbie_bin(&s, "built", 1));
    let out = s.stage(&["install", "--with-keys"]);
    refused_before_change(
        &s,
        &out,
        "does not load (errors above); nothing was changed",
    );
    let src = s.configs().canonicalize().unwrap().join("keys");
    assert!(stderr(&out).contains(&format!("{}/settings.toml:1:1: bad", src.display())));
}

#[test]
fn a_failed_copy_leaves_the_installed_tree_and_everything_else_as_it_was() {
    let s = Scratch::new("keys-cp");
    ok(&s.stage(&["install", "--with-keys"]));
    fs::remove_file(s.staged(CABBIE_EXE)).unwrap();
    write(&s.configs().join("keys/settings.toml"), "# two\n");
    // A copy that writes part of the tree, then fails.
    s.stub("cp", "#!/bin/sh\n[ \"$1\" = -RP ] || exec /usr/bin/cp \"$@\"\nmkdir -p \"$3\"\necho partial >\"$3/settings.toml\"\nexit 1\n");
    let out = s.stage(&["install"]);
    refused(
        &out,
        1,
        &format!("{} was left as it was", s.sys(SHIPPED_ROOT)),
    );
    assert_eq!(tree_files(&keys(&s)), pairs(&KEYS));
    assert_eq!(
        names(&s.staged(SHARE)),
        ["accels", "borders", "keys", "menus"]
    );
    assert!(!s.staged(CABBIE_EXE).exists());
}

#[test]
fn a_failed_swap_puts_the_previous_tree_back() {
    let s = Scratch::new("keys-mv");
    ok(&s.stage(&["install", "--with-keys"]));
    write(&s.configs().join("keys/settings.toml"), "# two\n");
    s.stub(
        "mv",
        "#!/bin/sh\ncase $1 in *.keys.new) exit 1 ;; esac\nexec /usr/bin/mv \"$@\"\n",
    );
    let out = s.stage(&["install"]);
    refused(&out, 1, "the previous tree, if any, was put back");
    assert_eq!(tree_files(&keys(&s)), pairs(&KEYS));
    assert_eq!(
        names(&s.staged(SHARE)),
        ["accels", "borders", "keys", "menus"]
    );
}

#[test]
fn uninstall_removes_the_trees_and_an_empty_parent() {
    let s = Scratch::new("keys-uninstall");
    ok(&s.stage(&["install", "--with-keys"]));
    fs::create_dir_all(s.staged(&format!("{SHARE}/.keys.old"))).unwrap();
    let out = ok(&s.stage(&["uninstall"]));
    assert!(!s.staged(SHARE).exists(), "{out}");
    assert!(s.staged("/usr/share").is_dir());
    let out = ok(&s.stage(&["uninstall"]));
    assert!(
        out.contains(&format!("absent: {}\n", s.sys(SHARE))),
        "{out}"
    );
}

#[test]
fn uninstall_keeps_the_parent_when_something_else_uses_it() {
    for sibling in ["other/config.toml", ".hidden", "menus.bak", ".menus"] {
        let s = Scratch::new("keys-sibling");
        ok(&s.stage(&["install", "--with-keys"]));
        let theirs = s.staged(SHARE).join(sibling);
        write(&theirs, "theirs\n");
        let out = ok(&s.stage(&["uninstall"]));
        assert!(!Path::new(&keys(&s)).exists(), "{out}");
        assert_eq!(read(&theirs), "theirs\n");
        assert_eq!(
            names(&s.staged(SHARE)),
            [sibling.split('/').next().unwrap()]
        );
        assert!(
            out.contains(&format!(
                "kept: {} holds more than EscapeFromNY's data\n",
                s.sys(SHARE)
            )),
            "{sibling}\n{out}"
        );
    }
}
