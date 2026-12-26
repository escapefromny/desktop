//! uninstall into a scratch DESTDIR, for each combination of parts that
//! may be installed: it removes what install added and nothing else.
//! Nothing here touches the machine (see support/mod.rs).

mod support;

use support::old::THEIR_QUIRKS;
use support::*;

/// Files of someone else's next to ours, kept through everything.
const NEIGHBOURS: [&str; 3] = [
    "/usr/local/bin/other",
    "/usr/local/lib/systemd/user/other.service",
    "/etc/udev/rules.d/60-other.rules",
];

fn with_neighbours(tag: &str) -> Scratch {
    let s = Scratch::new(tag);
    for path in NEIGHBOURS {
        write(&s.staged(path), "not ours\n");
    }
    write(&s.staged(QUIRKS), THEIR_QUIRKS);
    write(
        &s.home()
            .join(".local/share/gnome-shell/extensions/other@x/metadata.json"),
        "{}\n",
    );
    s
}

/// Only the neighbours are left.
fn only_neighbours_left(s: &Scratch, what: &str) {
    let mut left: Vec<String> = tree_files(&s.staged(""))
        .into_iter()
        .map(|(p, _)| format!("/{p}"))
        .collect();
    left.sort();
    let mut want: Vec<String> = NEIGHBOURS.iter().map(|p| p.to_string()).collect();
    want.push(QUIRKS.to_owned());
    want.sort();
    assert_eq!(left, want, "{what}");
    assert_eq!(read(&s.staged(QUIRKS)), THEIR_QUIRKS, "{what}");
    assert!(!s.staged_ext().exists(), "{what}");
    assert!(!s.staged(SHARE).exists(), "{what}");
}

#[test]
fn uninstall_removes_everything_install_added_and_nothing_else() {
    for shell in SHELLS {
        for keys in [&["install", "--with-keys"][..], &["install"]] {
            let s = with_neighbours(&format!("un-{shell}"));
            ok(&s.stage_in(shell, keys));
            let out = ok(&s.stage_in(shell, &["uninstall"]));
            assert!(
                out.contains(&format!(
                    "skip (DESTDIR): gnome-extensions disable snake@escapefromny\n\
                     skip (DESTDIR): gjs -m {}/window-buttons/reset.js\n\
                     skip (DESTDIR): systemctl --user disable --now snake.service\n",
                    s.ext()
                )),
                "{shell}: the extension and units come before any removal\n{out}"
            );
            assert!(
                !out[..out.find("disable --now snake").unwrap()].contains("+ "),
                "{out}"
            );
            only_neighbours_left(&s, &format!("{shell} {keys:?}"));
            assert_eq!(s.calls(), "", "{shell}");
            assert!(
                out.ends_with("uninstalled. The extension's settings were left as they are.\n"),
                "{out}"
            );
        }
    }
}

#[test]
fn uninstall_says_which_parts_it_found() {
    let s = Scratch::new("un-which");
    ok(&s.stage(&["install", "--with-keys"]));
    let out = ok(&s.stage(&["uninstall"]));
    assert!(
        out.starts_with("# Mac keys: installed, so removed too\n"),
        "{out}"
    );
    assert!(
        out.contains("skip (DESTDIR): systemctl --user disable --now cabbie.service\n"),
        "{out}"
    );
    ok(&s.stage(&["install"]));
    let out = ok(&s.stage(&["uninstall"]));
    assert!(out.starts_with("# Mac keys: not installed\n"), "{out}");
    assert!(!out.contains("cabbie"), "{out}");
}

#[test]
fn uninstalling_with_nothing_installed_is_harmless() {
    let s = with_neighbours("un-nothing");
    for _ in 0..2 {
        let out = ok(&s.stage(&["uninstall"]));
        for absent in [
            format!("absent: {}/window-buttons/reset.js\n", s.ext()),
            format!("absent: {}\n", s.sys(SHARE)),
            format!("absent: {}\n", s.ext()),
        ] {
            assert!(out.contains(&absent), "{absent:?}\n{out}");
        }
        only_neighbours_left(&s, "nothing");
    }
}

#[test]
fn uninstall_keeps_cabbies_files_someone_changed() {
    let s = Scratch::new("un-changed");
    ok(&s.stage(&["install", "--with-keys"]));
    write(&s.staged(MODULES), "uinput\nevdev\n");
    write(&s.staged(RULE), "# edited\n");
    let out = ok(&s.stage(&["uninstall"]));
    for path in [MODULES, RULE] {
        assert!(s.staged(path).exists(), "{path}");
        assert!(
            out.contains(&format!("kept: {} differs", s.sys(path))),
            "{out}"
        );
    }
    assert!(
        !s.staged(QUIRKS).exists(),
        "a quirks file holding only cabbie's block goes"
    );
    // Again: changed files are not the keys part (keys_kept.rs), and stay.
    let out = ok(&s.stage(&["uninstall"]));
    assert!(out.contains("# Mac keys: not installed\n"), "{out}");
    assert_eq!(read(&s.staged(MODULES)), "uinput\nevdev\n");
    assert_eq!(read(&s.staged(RULE)), "# edited\n");
}

#[test]
fn a_dry_run_uninstall_changes_nothing() {
    let s = with_neighbours("un-dry");
    ok(&s.stage(&["install", "--with-keys"]));
    let before = tree_files(&s.dest());
    let out = ok(&s.stage(&["uninstall", "--dry-run"]));
    assert!(
        out.contains(&format!("+ rm -rf {}\n", s.staged_ext().display())),
        "{out}"
    );
    assert!(
        out.contains(&format!("+ rmdir {}\n", s.staged(SHARE).display())),
        "{out}"
    );
    assert!(out.ends_with("dry run: nothing was changed.\n"), "{out}");
    assert_eq!(tree_files(&s.dest()), before);
}
