//! The keys option (MR-12, MR-14): --with-keys installs the Mac keys and
//! turns them on, --without-keys leaves them out and removes an earlier
//! install, and neither keeps what is there. keyboard-enabled: set with
//! --with-keys; with neither, for kept keys, set only when it has no user
//! value; never written with --without-keys. Nothing here touches the
//! machine (see support/mod.rs).

mod support;

use support::old::THEIR_QUIRKS;
use support::*;

const SET_KEYBOARD: &str = "gsettings --schemadir ";

fn keyboard_set_line(s: &Scratch) -> String {
    format!(
        "gsettings --schemadir {}/schemas set {SCHEMA} keyboard-enabled true\n",
        s.ext()
    )
}

/// Every file of the keys part, as a system path.
const KEYS_FILES: [&str; 7] = [
    CABBIE_EXE,
    CABBIE_UNIT,
    RULE,
    MODULES,
    MODPROBE,
    QUIRKS,
    "/usr/share/escapefromny/keys",
];

fn keys_installed(s: &Scratch, staged: bool) -> Vec<bool> {
    KEYS_FILES
        .iter()
        .map(|p| if staged { s.staged(p) } else { s.live_path(p) }.exists())
        .collect()
}

#[test]
fn a_fresh_install_leaves_the_keys_out_unless_asked() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("opt-fresh-{shell}"));
        let out = ok(&s.stage_in(shell, &["install"]));
        assert!(
            out.contains("# Mac keys: not installed, and left out (--with-keys adds them)\n"),
            "{out}"
        );
        assert_eq!(keys_installed(&s, true), [false; 7], "{shell}");
        assert!(!s.builds().contains("-p cabbie"), "{shell}");

        let out = ok(&s.live_in(shell, &["install"]));
        assert!(!s.calls().contains("cabbie"), "{shell}\n{}", s.calls());
        assert!(
            !s.calls().contains("gsettings"),
            "{shell}: no setting written\n{}",
            s.calls()
        );
        assert!(!out.contains("keyboard-enabled"), "{shell}\n{out}");
    }
}

#[test]
fn with_keys_installs_them_and_turns_them_on() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("opt-with-{shell}"));
        let out = ok(&s.stage_in(shell, &["install", "--with-keys"]));
        assert!(out.contains("# Mac keys: install (--with-keys)\n"), "{out}");
        assert_eq!(keys_installed(&s, true), [true; 7], "{shell}");
        // Live, even over a user value of false: the option is explicit.
        s.set_dconf_keyboard("false");
        ok(&s.live_in(shell, &["install", "--with-keys"]));
        assert!(
            s.calls().ends_with(&keyboard_set_line(&s)),
            "{shell}\n{}",
            s.calls()
        );
        assert_eq!(
            s.gsetting(SCHEMA, "keyboard-enabled").as_deref(),
            Some("true")
        );
    }
}

#[test]
fn neither_option_upgrades_installed_keys_and_turns_them_on_only_without_a_user_value() {
    for (user, written) in [(None, true), (Some("false"), false), (Some("true"), false)] {
        let s = Scratch::new("opt-keep");
        s.old_install(false, true);
        if let Some(v) = user {
            s.set_dconf_keyboard(v);
        }
        let out = ok(&s.live(&["install"]));
        assert!(
            out.contains("# Mac keys: installed, so upgraded (--without-keys removes them)\n"),
            "{out}"
        );
        assert!(s.builds().contains("-p cabbie"), "{}", s.builds());
        assert!(
            s.calls()
                .contains("systemctl --user enable cabbie.service\n")
        );
        let key = "/org/gnome/shell/extensions/escapefromny/keyboard-enabled";
        if written {
            assert!(
                out.contains(&format!(
                    "# {key} has no user value, and its default may be off: set it\n"
                )),
                "{out}"
            );
            assert!(s.calls().ends_with(&keyboard_set_line(&s)), "{}", s.calls());
        } else {
            assert!(
                out.contains(&format!(
                    "kept: {key} has the user value {}\n",
                    user.unwrap()
                )),
                "{out}"
            );
            assert!(!s.calls().contains(SET_KEYBOARD), "{user:?}\n{}", s.calls());
        }
    }
}

#[test]
fn a_dry_run_prints_the_conditional_write() {
    let s = Scratch::new("opt-dry");
    s.old_install(false, true);
    let out = ok(&s.live(&["install", "--dry-run"]));
    assert!(
        out.contains(&format!(
            "has no user value, and its default may be off: set it\n+ {}",
            keyboard_set_line(&s)
        )),
        "{out}"
    );
    s.set_dconf_keyboard("false");
    let out = ok(&s.live(&["install", "--dry-run"]));
    assert!(
        out.contains("keyboard-enabled has the user value false\n"),
        "{out}"
    );
    s.old_install(true, true);
    let out = ok(&s.stage(&["install"]));
    assert!(
        out.contains(&format!(
            "skip (DESTDIR): {} (if /org/gnome/shell/extensions/escapefromny/keyboard-enabled has no user value)\n",
            keyboard_set_line(&s).trim_end()
        )),
        "{out}"
    );
    // --with-keys before the extension's first install: no schema to read.
    let s = Scratch::new("opt-dry-fresh");
    let out = ok(&s.live(&["install", "--with-keys", "--dry-run"]));
    assert!(
        out.contains(&format!("+ {}", keyboard_set_line(&s))),
        "{out}"
    );
    assert_eq!(s.calls(), "");
}

#[test]
fn without_dconf_kept_keys_are_left_as_they_are_with_a_note() {
    let s = Scratch::new("opt-nodconf");
    s.patch(
        "lib/gnome.sh",
        "command -v dconf",
        "command -v efny-test-no-dconf",
    );
    s.old_install(false, true);
    let out = ok(&s.live(&["install"]));
    assert!(out.contains("note: no dconf, so /org/gnome/shell/extensions/escapefromny/keyboard-enabled was not checked"), "{out}");
    assert!(!s.calls().contains(SET_KEYBOARD));
}

#[test]
fn without_keys_removes_an_earlier_install_and_writes_no_setting() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("opt-without-{shell}"));
        ok(&s.stage_in(shell, &["install", "--with-keys"]));
        let theirs = format!("{THEIR_QUIRKS}\n{}", quirk_block());
        write(&s.staged(QUIRKS), &theirs);
        let out = ok(&s.stage_in(shell, &["install", "--without-keys"]));
        assert!(
            out.contains("# Mac keys: remove the earlier install (--without-keys)\n"),
            "{out}"
        );
        assert_eq!(
            keys_installed(&s, true),
            [false, false, false, false, false, true, false],
            "{shell}"
        );
        assert_eq!(read(&s.staged(QUIRKS)), THEIR_QUIRKS, "{shell}");
        assert!(s.staged(SNAKE_EXE).is_file() && s.staged(&format!("{SHARE}/menus")).is_dir());
        assert!(!out.contains("keyboard-enabled"), "{shell}\n{out}");
        assert!(!s.builds().ends_with("-p cabbie\n"), "{shell}");
    }
    // Live: cabbie is stopped first; no GNOME setting is touched.
    let s = Scratch::new("opt-without-live");
    s.old_install(false, true);
    let out = ok(&s.live(&["install", "--without-keys"]));
    let calls = s.calls();
    in_order(
        &calls,
        &[
            "systemctl --user show --property=LoadState --property=ActiveState cabbie.service\n",
            "systemctl --user disable --now cabbie.service\n",
            &format!("sudo rm -f {}\n", s.sys(CABBIE_UNIT)),
            &format!("sudo rm -f {}\n", s.sys(CABBIE_EXE)),
            "sudo install -D -m 0755 ",
        ],
    );
    assert!(!calls.contains("gsettings"), "{calls}");
    assert!(!calls.contains("enable cabbie"), "{calls}");
    assert!(!out.contains("cabbie.service starts"), "{out}");
}

#[test]
fn without_keys_on_a_machine_without_them_removes_nothing() {
    let s = Scratch::new("opt-without-none");
    let out = ok(&s.live(&["install", "--without-keys"]));
    assert!(
        out.contains("# Mac keys: not installed, and left out (--without-keys)\n"),
        "{out}"
    );
    assert!(!s.calls().contains("cabbie"), "{}", s.calls());
}

#[test]
fn any_one_file_of_the_keys_part_counts_as_installed() {
    let ours = [
        (CABBIE_EXE, String::from("x")),
        (CABBIE_UNIT, String::from("x")),
        (
            "/usr/share/escapefromny/keys/settings.toml",
            String::from("x"),
        ),
        (RULE, asset("70-cabbie-input.rules")),
        (MODPROBE, asset("hid-apple.conf")),
        (MODULES, asset("uinput.conf")),
        (QUIRKS, quirk_block()),
    ];
    for (path, text) in &ours {
        let s = Scratch::new("opt-detect");
        write(&s.staged(path), text);
        let out = ok(&s.stage(&["install"]));
        assert!(
            out.contains("# Mac keys: installed, so upgraded"),
            "{path}\n{out}"
        );
    }
    // Someone else's modules file or quirks alone is not cabbie's, nor is
    // a rule or hid_apple file that no longer is (removal keeps those).
    for (path, text) in [
        (MODULES, "uinput\n"),
        (QUIRKS, THEIR_QUIRKS),
        (RULE, "x"),
        (MODPROBE, "x"),
    ] {
        let s = Scratch::new("opt-detect-foreign");
        write(&s.staged(path), text);
        let out = ok(&s.stage(&["install"]));
        assert!(out.contains("# Mac keys: not installed"), "{path}\n{out}");
        assert_eq!(read(&s.staged(path)), text);
    }
}
