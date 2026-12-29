//! Removing the Mac keys (uninstall, install --without-keys) resets the two
//! GNOME settings the keys part set, each only while it still holds the
//! value install set; a dry run says what it would reset and resets
//! nothing, and DESTDIR reads and resets no setting. Against the gsettings
//! stub (support/stubs.rs); nothing here touches the live settings.

mod support;

use support::*;

const MUTTER: &str = "org.gnome.mutter";
const BINDINGS: &str = "org.gnome.shell.keybindings";
/// The values install sets, as `gsettings get` prints them.
const OVERLAY: &str = "''";
const OVERVIEW: &str = "['<Shift><Control>space']";
/// Values a user might have chosen since.
const THEIR_OVERLAY: &str = "'Super_R'";
const THEIR_OVERVIEW: &str = "['<Super>space']";

/// The two runs that remove the keys.
const REMOVALS: [&[&str]; 2] = [&["install", "--without-keys"], &["uninstall"]];

const RESET_CALLS: &str = "gsettings reset org.gnome.mutter overlay-key\n\
                           gsettings reset org.gnome.shell.keybindings toggle-overview\n";

fn args<'a>(removal: &[&'a str], dry: bool) -> Vec<&'a str> {
    let mut args = removal.to_vec();
    if dry {
        args.push("--dry-run");
    }
    args
}

/// A live machine with the keys installed and the two settings at
/// `overlay` and `overview`.
fn keys_machine(tag: &str, overlay: &str, overview: &str) -> Scratch {
    let s = Scratch::new(tag);
    s.old_install(false, true);
    s.set_gsetting(MUTTER, "overlay-key", overlay);
    s.set_gsetting(BINDINGS, "toggle-overview", overview);
    s
}

/// The gsettings calls that change something.
fn gsettings_calls(s: &Scratch) -> String {
    s.calls()
        .lines()
        .filter(|l| l.starts_with("gsettings "))
        .map(|l| format!("{l}\n"))
        .collect()
}

fn reset_line(schema: &str, key: &str, value: &str) -> String {
    format!("reset: {schema} {key} from {value} to GNOME's default\n")
}

fn would_reset_line(schema: &str, key: &str, value: &str) -> String {
    format!("would {}", reset_line(schema, key, value))
}

fn left_line(schema: &str, key: &str, current: &str, value: &str) -> String {
    format!(
        "unchanged: {schema} {key} is {current}, not the {value} the Mac keys set, so it was left as it is\n"
    )
}

/// The last line of a real run.
fn last_line(removal: &[&str]) -> &'static str {
    if removal[0] == "uninstall" {
        "uninstalled. The extension's settings were left as they are.\n"
    } else {
        "GNOME Shell loads the extension's new code, and hauk's, at the next login.\n"
    }
}

#[test]
fn removing_the_keys_resets_the_settings_install_set() {
    for shell in SHELLS {
        for removal in REMOVALS {
            let what = format!("{shell} {removal:?}");
            let s = keys_machine(&format!("reset-{shell}"), OVERLAY, OVERVIEW);
            let out = ok(&s.live_in(shell, removal));
            in_order(
                &out,
                &[
                    &reset_line(MUTTER, "overlay-key", OVERLAY),
                    &reset_line(BINDINGS, "toggle-overview", OVERVIEW),
                ],
            );
            assert!(out.ends_with(last_line(removal)), "{what}\n{out}");
            assert!(!out.contains("`gsettings reset"), "{what}: no note\n{out}");
            assert_eq!(gsettings_calls(&s), RESET_CALLS, "{what}");
            assert_eq!(s.gsetting(MUTTER, "overlay-key"), None, "{what}");
            assert_eq!(s.gsetting(BINDINGS, "toggle-overview"), None, "{what}");
            // After cabbie stops: Super must not open the overview while
            // cabbie still turns Ctrl into it.
            in_order(
                &s.calls(),
                &[
                    "systemctl --user disable --now cabbie.service\n",
                    "gsettings reset org.gnome.mutter overlay-key\n",
                ],
            );
            // The extension's own setting is not the installer's to reset.
            assert_eq!(
                s.gsetting(SCHEMA, "keyboard-enabled").as_deref(),
                Some("false"),
                "{what}"
            );
        }
    }
}

#[test]
fn a_setting_the_user_changed_since_is_left_alone() {
    let cases = [
        (THEIR_OVERLAY, OVERVIEW),
        (OVERLAY, THEIR_OVERVIEW),
        (THEIR_OVERLAY, THEIR_OVERVIEW),
    ];
    for shell in SHELLS {
        for removal in REMOVALS {
            for (overlay, overview) in cases {
                let what = format!("{shell} {removal:?} {overlay} {overview}");
                let s = keys_machine(&format!("reset-theirs-{shell}"), overlay, overview);
                let out = ok(&s.live_in(shell, removal));
                let mut calls = String::new();
                let mut lines = Vec::new();
                for (schema, key, now, ours) in [
                    (MUTTER, "overlay-key", overlay, OVERLAY),
                    (BINDINGS, "toggle-overview", overview, OVERVIEW),
                ] {
                    if now == ours {
                        lines.push(reset_line(schema, key, ours));
                        calls.push_str(&format!("gsettings reset {schema} {key}\n"));
                        assert_eq!(s.gsetting(schema, key), None, "{what}");
                    } else {
                        lines.push(left_line(schema, key, now, ours));
                        assert_eq!(s.gsetting(schema, key).as_deref(), Some(now), "{what}");
                    }
                }
                in_order(&out, &[&lines[0], &lines[1]]);
                assert_eq!(gsettings_calls(&s), calls, "{what}");
                assert!(out.ends_with(last_line(removal)), "{what}\n{out}");
            }
        }
    }
}

#[test]
fn a_dry_run_says_what_it_would_reset_and_resets_nothing() {
    for shell in SHELLS {
        for removal in REMOVALS {
            let dry = args(removal, true);
            let what = format!("{shell} {dry:?}");
            let s = keys_machine(&format!("reset-dry-{shell}"), OVERLAY, OVERVIEW);
            let out = ok(&s.live_in(shell, &dry));
            in_order(
                &out,
                &[
                    &would_reset_line(MUTTER, "overlay-key", OVERLAY),
                    &would_reset_line(BINDINGS, "toggle-overview", OVERVIEW),
                    "dry run: nothing was changed.\n",
                ],
            );
            assert!(out.ends_with("dry run: nothing was changed.\n"), "{what}");
            assert!(!out.contains("\nreset: "), "{what}\n{out}");
            assert_eq!(s.calls(), "", "{what}");
            assert_eq!(
                s.gsetting(MUTTER, "overlay-key").as_deref(),
                Some(OVERLAY),
                "{what}"
            );
            assert_eq!(
                s.gsetting(BINDINGS, "toggle-overview").as_deref(),
                Some(OVERVIEW),
                "{what}"
            );

            let s = keys_machine(
                &format!("reset-dry-theirs-{shell}"),
                THEIR_OVERLAY,
                OVERVIEW,
            );
            let out = ok(&s.live_in(shell, &dry));
            in_order(
                &out,
                &[
                    &left_line(MUTTER, "overlay-key", THEIR_OVERLAY, OVERLAY),
                    &would_reset_line(BINDINGS, "toggle-overview", OVERVIEW),
                ],
            );
            assert_eq!(s.calls(), "", "{what}");
        }
    }
}

#[test]
fn destdir_reads_and_resets_no_setting() {
    for shell in SHELLS {
        for removal in REMOVALS {
            for dry in [false, true] {
                let run = args(removal, dry);
                let s = Scratch::new(&format!("reset-staged-{shell}"));
                s.old_install(true, true);
                // Records every call, reads included, and fails them all.
                s.stub_case("gsettings", "exit 1");
                let out = ok(&s.stage_in(shell, &run));
                in_order(
                    &out,
                    &[
                        "skip (DESTDIR): gsettings reset org.gnome.mutter overlay-key (if it is still '')\n",
                        "skip (DESTDIR): gsettings reset org.gnome.shell.keybindings toggle-overview (if it is still ['<Shift><Control>space'])\n",
                    ],
                );
                assert_eq!(s.calls(), "", "{shell} {run:?}");
            }
        }
    }
}

#[test]
fn a_setting_gsettings_cannot_read_or_reset_is_a_note() {
    for removal in REMOVALS {
        let s = keys_machine("reset-unreadable", OVERLAY, OVERVIEW);
        std::fs::remove_file(s.dir.join("gsettings/org.gnome.mutter.overlay-key")).unwrap();
        let out = ok(&s.live(removal));
        in_order(
            &out,
            &[
                "note: cannot read org.gnome.mutter overlay-key (above), so it was left as it is; \
                 if it is still '', run `gsettings reset org.gnome.mutter overlay-key`\n",
                &reset_line(BINDINGS, "toggle-overview", OVERVIEW),
            ],
        );
        assert!(out.ends_with(last_line(removal)), "{removal:?}\n{out}");

        let s = keys_machine("reset-fails", OVERLAY, OVERVIEW);
        s.stub(
            "gsettings",
            "#!/bin/sh\ncase $1:$3 in\nget:overlay-key) echo \"''\" ;;\n\
             get:*) echo \"['<Shift><Control>space']\" ;;\n*) exit 1 ;;\nesac\n",
        );
        let out = ok(&s.live(removal));
        in_order(
            &out,
            &[
                "note: cannot reset org.gnome.mutter overlay-key (above); it is still ''; \
                 run `gsettings reset org.gnome.mutter overlay-key`\n",
                "note: cannot reset org.gnome.shell.keybindings toggle-overview (above); \
                 it is still ['<Shift><Control>space']; \
                 run `gsettings reset org.gnome.shell.keybindings toggle-overview`\n",
            ],
        );
        assert!(out.ends_with(last_line(removal)), "{removal:?}\n{out}");
    }
}

#[test]
fn nothing_is_reset_when_no_keys_are_removed() {
    let runs: [&[&str]; 8] = [
        &["install", "--without-keys"],
        &["install", "--without-keys", "--dry-run"],
        &["install"],
        &["install", "--dry-run"],
        &["install", "--with-keys"],
        &["install", "--with-keys", "--dry-run"],
        &["uninstall"],
        &["uninstall", "--dry-run"],
    ];
    let no_reset = |s: &Scratch, out: &str, what: &str| {
        assert!(!out.contains("reset: org.gnome"), "{what}\n{out}");
        assert!(!out.contains("gsettings reset"), "{what}\n{out}");
        assert!(!s.calls().contains("gsettings reset"), "{what}");
    };
    // A fresh machine: no keys to remove.
    for run in runs {
        let s = Scratch::new("reset-none");
        no_reset(&s, &ok(&s.live(run)), &format!("live {run:?}"));
        let s = Scratch::new("reset-none-staged");
        no_reset(&s, &ok(&s.stage(run)), &format!("staged {run:?}"));
    }
    // Keys there and kept or reinstalled: their settings stay.
    for run in &runs[2..6] {
        let s = keys_machine("reset-kept", OVERLAY, OVERVIEW);
        no_reset(&s, &ok(&s.live(run)), &format!("kept {run:?}"));
    }
}
