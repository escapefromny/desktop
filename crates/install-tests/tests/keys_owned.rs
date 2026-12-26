//! The keys part never overwrites or deletes what it did not install: a
//! modules-load file someone else wrote, and the quirks file when cabbie's
//! block in it has no end marker. Into a scratch DESTDIR; nothing here
//! touches the machine (see support/mod.rs).

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use support::*;

/// A scratch with `text` at `path` before any install.
fn with_file(tag: &str, path: &str, text: &str) -> Scratch {
    let s = Scratch::new(tag);
    write(&s.staged(path), text);
    s
}

/// Nothing of the install happened.
fn nothing_installed(s: &Scratch, what: &str) {
    for path in [SNAKE_EXE, CABBIE_EXE, RULE, CABBIE_UNIT, SHARE] {
        assert!(!s.staged(path).exists(), "{what}: {path} was installed");
    }
    assert!(!s.staged_ext().exists(), "{what}");
    assert!(s.builds_left().is_empty(), "{what}");
}

#[test]
fn a_foreign_modules_file_that_loads_uinput_is_kept_through_install_and_uninstall() {
    let theirs = "uinput\nvhci-hcd\n";
    let s = with_file("mod-foreign", MODULES, theirs);
    let out = ok(&s.stage(&["install", "--with-keys"]));
    assert_eq!(read(&s.staged(MODULES)), theirs);
    let m = s.sys(MODULES);
    assert!(
        out.contains(&format!(
            "kept: {m} is not cabbie's, and already loads uinput"
        )),
        "{out}"
    );
    assert!(
        !out.lines().any(|l| l.starts_with("+ ") && l.ends_with(&m)),
        "{out}"
    );
    assert!(
        s.staged(CABBIE_EXE).exists(),
        "everything else still installs"
    );
    let out = ok(&s.stage(&["uninstall"]));
    assert_eq!(read(&s.staged(MODULES)), theirs);
    assert!(out.contains(&format!("kept: {m} differs")), "{out}");
}

#[test]
fn a_foreign_modules_file_identical_to_a_bare_uinput_line_is_not_cabbies() {
    // Not byte-for-byte cabbie's (which carries its own comment), so it is
    // never claimed.
    let s = with_file("mod-bare", MODULES, "uinput\n");
    ok(&s.stage(&["install", "--with-keys"]));
    ok(&s.stage(&["uninstall"]));
    assert_eq!(read(&s.staged(MODULES)), "uinput\n");
}

#[test]
fn a_foreign_modules_file_without_uinput_is_refused_before_any_change() {
    let theirs = "# mine\nvhci-hcd\n";
    let s = with_file("mod-refuse", MODULES, theirs);
    for args in [
        &["install", "--with-keys"][..],
        &["install", "--with-keys", "--dry-run"],
    ] {
        let out = s.stage(args);
        refused(
            &out,
            1,
            &format!(
                "error: {} exists, is not cabbie's and does not load uinput",
                s.sys(MODULES)
            ),
        );
        assert_eq!(read(&s.staged(MODULES)), theirs);
        nothing_installed(&s, &format!("{args:?}"));
        assert_eq!(s.builds(), "", "refused before building");
    }
    // Without the keys it plays no part.
    ok(&s.stage(&["install"]));
    assert_eq!(read(&s.staged(MODULES)), theirs);
}

#[test]
fn cabbies_own_modules_file_is_replaced_and_removed() {
    let s = with_file("mod-ours", MODULES, &asset("uinput.conf"));
    let out = ok(&s.stage(&["install"]));
    assert!(out.contains("# Mac keys: installed, so upgraded"), "{out}");
    assert!(!out.contains("kept:"), "{out}");
    assert_eq!(read(&s.staged(MODULES)), asset("uinput.conf"));
    ok(&s.stage(&["uninstall"]));
    assert!(!s.staged(MODULES).exists());
}

#[test]
fn a_begin_marker_without_an_end_is_refused_and_the_file_left_as_it_is() {
    let theirs = "# cabbie begin\n[cabbie keyboard]\nMatchName=cabbie keyboard\n\n\
                  [Theirs]\nMatchName=Foo\nAttrPalmPressureThreshold=150\n";
    let s = with_file("quirks-open", QUIRKS, theirs);
    let needle = format!(
        "error: {} has a `# cabbie begin` line with no `# cabbie end` after it",
        s.sys(QUIRKS)
    );
    // The block alone counts as an earlier install, so every form refuses.
    for args in [
        &["install"][..],
        &["install", "--with-keys"],
        &["install", "--without-keys"],
        &["install", "--dry-run"],
        &["uninstall"],
    ] {
        refused(&s.stage(args), 1, &needle);
        assert_eq!(read(&s.staged(QUIRKS)), theirs, "{args:?}");
        nothing_installed(&s, &format!("{args:?}"));
    }
}

#[test]
fn a_second_begin_inside_the_block_is_refused_too() {
    let theirs = "# cabbie begin\n[a]\n# cabbie begin\n[b]\n# cabbie end\n[Theirs]\n";
    let s = with_file("quirks-nested", QUIRKS, theirs);
    refused(
        &s.stage(&["install", "--with-keys"]),
        1,
        "has a `# cabbie begin` line",
    );
    assert_eq!(read(&s.staged(QUIRKS)), theirs);
}

#[test]
fn an_uninstall_refused_for_the_quirks_file_changes_nothing() {
    let s = Scratch::new("quirks-uninstall");
    ok(&s.stage(&["install", "--with-keys"]));
    let open = "[Mine]\n# cabbie begin\n[cabbie keyboard]\n";
    fs::write(s.staged(QUIRKS), open).unwrap();
    let before = tree_files(&s.dest());
    for args in [&["uninstall"][..], &["install", "--without-keys"]] {
        let out = s.stage(args);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        assert!(
            !stdout(&out).contains("systemctl"),
            "refused before the unit is stopped"
        );
        assert!(
            !stdout(&out).contains("gnome-extensions"),
            "and before the extension's reset"
        );
        assert_eq!(tree_files(&s.dest()), before, "{args:?}");
    }
}

#[test]
fn a_closed_block_still_installs_and_uninstalls() {
    let theirs = "[Theirs]\nMatchName=Foo\n\n# cabbie begin\n[old]\n# cabbie end\n";
    let s = with_file("quirks-closed", QUIRKS, theirs);
    ok(&s.stage(&["install"]));
    assert_eq!(
        read(&s.staged(QUIRKS)),
        format!("[Theirs]\nMatchName=Foo\n\n{}", quirk_block())
    );
    ok(&s.stage(&["uninstall"]));
    assert_eq!(read(&s.staged(QUIRKS)), "[Theirs]\nMatchName=Foo\n");
}

#[test]
fn an_unreadable_quirks_file_is_reported_as_unreadable_not_as_a_marker_problem() {
    let theirs = "[Theirs]\nMatchName=Foo\n";
    let s = with_file("quirks-unreadable", QUIRKS, theirs);
    let staged = s.staged(QUIRKS);
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(fs::read(&staged).is_err(), "precondition: not run as root");
    for args in [
        &["install", "--with-keys"][..],
        &["install", "--dry-run"],
        &["install"],
        &["uninstall"],
    ] {
        let out = s.stage(args);
        refused(&out, 1, &format!("error: cannot read {}", s.sys(QUIRKS)));
        assert!(!stderr(&out).contains("# cabbie begin"), "{args:?}");
        nothing_installed(&s, &format!("{args:?}"));
    }
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(read(&staged), theirs);
}

#[test]
fn files_with_cabbies_name_are_replaced_whatever_they_hold() {
    let s = Scratch::new("named");
    write(&s.staged(RULE), "# changed\n");
    write(&s.staged(MODPROBE), "options hid_apple fnmode=2\n");
    ok(&s.stage(&["install", "--with-keys"]));
    assert_eq!(read(&s.staged(RULE)), asset("70-cabbie-input.rules"));
    assert_eq!(read(&s.staged(MODPROBE)), asset("hid-apple.conf"));
    assert_eq!(mode(&s.staged(MODPROBE)), 0o644);
}
