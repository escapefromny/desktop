//! Restarting the daemons after an install (MR-17): snake always, cabbie
//! whenever the keys part is installed or kept, each with `try-restart`
//! right after its `enable`, so an upgrade never leaves an old daemon
//! running; a daemon that is not running is left for the next login. A
//! dry run prints the restarts and DESTDIR skips them; --without-keys and
//! uninstall restart no cabbie. A failed restart stops the install, the
//! same way for both units. Nothing here touches the machine (see
//! support/mod.rs).

mod support;

use std::path::Path;

use support::stubs::LOADED;
use support::*;

const ENABLE_CABBIE: &str = "systemctl --user enable cabbie.service\n";
const RESTART_CABBIE: &str = "systemctl --user try-restart cabbie.service\n";
const RESTART_SNAKE: &str = "systemctl --user try-restart snake.service\n";
const RESTARTED: &str = "cabbie.service was restarted if it was running; otherwise it starts at the next login, or now with `systemctl --user start cabbie.service`.";

/// The live install's calls restart cabbie once, right after enabling it,
/// and after snake's restart, the files and the udev steps; the GNOME
/// settings and the extension come after.
fn restarts_cabbie(s: &Scratch, out: &str, what: &str) {
    let calls = s.calls();
    assert_eq!(calls.matches(RESTART_CABBIE).count(), 1, "{what}\n{calls}");
    assert_eq!(calls.matches(RESTART_SNAKE).count(), 1, "{what}\n{calls}");
    in_order(
        &calls,
        &[
            &format!(" {}\n", s.sys(CABBIE_EXE)),
            &format!(" {}\n", s.sys(CABBIE_UNIT)),
            "systemctl --user daemon-reload\n",
            RESTART_SNAKE,
            "sudo modprobe uinput\n",
            &format!("{ENABLE_CABBIE}{RESTART_CABBIE}"),
            "gnome-extensions enable snake@escapefromny\n",
        ],
    );
    assert!(out.contains(RESTARTED), "{what}\n{out}");
    assert!(!out.contains("keeps its old binary"), "{what}\n{out}");
}

#[test]
fn keys_installed_fresh_are_restarted_after_enabling() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("rs-fresh-{shell}"));
        let out = ok(&s.live_in(shell, &["install", "--with-keys"]));
        assert!(out.contains("# Mac keys: install (--with-keys)\n"), "{out}");
        restarts_cabbie(&s, &out, shell);
    }
}

#[test]
fn keys_kept_on_upgrade_are_restarted() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("rs-kept-{shell}"));
        s.old_install(false, true);
        let out = ok(&s.live_in(shell, &["install"]));
        assert!(
            out.contains("# Mac keys: installed, so upgraded (--without-keys removes them)\n"),
            "{out}"
        );
        restarts_cabbie(&s, &out, shell);
    }
}

#[test]
fn with_keys_over_installed_keys_restarts_cabbie() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("rs-with-{shell}"));
        s.old_install(false, true);
        let out = ok(&s.live_in(shell, &["install", "--with-keys"]));
        restarts_cabbie(&s, &out, shell);
    }
}

#[test]
fn without_keys_restarts_no_cabbie() {
    for shell in SHELLS {
        for had in [true, false] {
            let what = format!("{shell}, keys installed before: {had}");
            let s = Scratch::new(&format!("rs-without-{shell}-{had}"));
            if had {
                s.old_install(false, true);
            }
            let out = ok(&s.live_in(shell, &["install", "--without-keys"]));
            let calls = s.calls();
            assert!(!calls.contains(RESTART_CABBIE), "{what}\n{calls}");
            assert!(!calls.contains(ENABLE_CABBIE), "{what}\n{calls}");
            assert_eq!(calls.matches(RESTART_SNAKE).count(), 1, "{what}\n{calls}");
            assert!(
                !out.contains("cabbie.service was restarted"),
                "{what}\n{out}"
            );
        }
    }
    // Neither option on a machine without the keys: no cabbie either.
    let s = Scratch::new("rs-neither-none");
    let out = ok(&s.live(&["install"]));
    assert!(!s.calls().contains("cabbie"), "{}", s.calls());
    assert!(!out.contains("cabbie.service"), "{out}");
}

#[test]
fn uninstall_restarts_nothing() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("rs-uninstall-{shell}"));
        s.old_install(false, true);
        ok(&s.live_in(shell, &["uninstall"]));
        let calls = s.calls();
        assert!(!calls.contains("restart"), "{shell}\n{calls}");
        assert!(
            calls.contains("systemctl --user disable --now cabbie.service\n"),
            "{shell}\n{calls}"
        );
        let s = Scratch::new(&format!("rs-uninstall-dry-{shell}"));
        s.old_install(false, true);
        let out = ok(&s.live_in(shell, &["uninstall", "--dry-run"]));
        assert!(!out.contains("restart"), "{shell}\n{out}");
    }
}

#[test]
fn a_dry_run_prints_the_restart_and_destdir_skips_it() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("rs-dry-{shell}"));
        s.old_install(false, true);
        let out = ok(&s.live_in(shell, &["install", "--dry-run"]));
        assert!(
            out.contains(&format!("+ {ENABLE_CABBIE}+ {RESTART_CABBIE}")),
            "{shell}\n{out}"
        );
        assert!(!s.calls().contains("systemctl"), "{shell}\n{}", s.calls());

        let s = Scratch::new(&format!("rs-dest-{shell}"));
        for args in [
            &["install", "--with-keys"][..],
            &["install", "--with-keys", "--dry-run"],
        ] {
            let out = ok(&s.stage_in(shell, args));
            assert!(
                out.contains(&format!(
                    "skip (DESTDIR): {ENABLE_CABBIE}skip (DESTDIR): {RESTART_CABBIE}"
                )),
                "{shell} {args:?}\n{out}"
            );
            assert_eq!(s.calls(), "", "{shell} {args:?}");
        }
        // Kept by the staged install above, so restarted (skipped) again.
        let out = ok(&s.stage_in(shell, &["install"]));
        assert!(
            out.contains(&format!("skip (DESTDIR): {RESTART_CABBIE}")),
            "{shell}\n{out}"
        );
        let out = ok(&s.stage_in(shell, &["install", "--without-keys"]));
        assert!(!out.contains("try-restart cabbie"), "{shell}\n{out}");
        assert!(
            out.contains(&format!("skip (DESTDIR): {RESTART_SNAKE}")),
            "{shell}\n{out}"
        );
    }
}

/// An install whose `try-restart` of `unit` fails, with `--with-keys`.
fn failed_restart(shell: &str, unit: &str) -> (Scratch, std::process::Output) {
    let s = Scratch::new(&format!("rs-fail-{unit}-{shell}"));
    s.stub_case(
        "systemctl",
        &format!(
            "{LOADED}\ncase \"$*\" in '--user try-restart {unit}.service') echo 'Job for {unit}.service failed.' >&2; exit 5 ;; esac"
        ),
    );
    let out = s.live_in(shell, &["install", "--with-keys"]);
    (s, out)
}

#[test]
fn a_failed_restart_stops_the_install_the_same_way_for_both_units() {
    for shell in SHELLS {
        for unit in ["snake", "cabbie"] {
            let what = format!("{shell} {unit}");
            let (s, out) = failed_restart(shell, unit);
            // The install stops with systemctl's status and its message;
            // nothing after the restart runs, and there is no summary.
            assert_eq!(out.status.code(), Some(5), "{what}\n{}", stdout(&out));
            assert!(
                stderr(&out).contains(&format!("Job for {unit}.service failed.")),
                "{what}\n{}",
                stderr(&out)
            );
            assert!(!stdout(&out).contains("\ninstalled EscapeFromNY"), "{what}");
            let calls = s.calls();
            assert!(
                calls.ends_with(&format!("systemctl --user try-restart {unit}.service\n")),
                "{what}\n{calls}"
            );
            assert!(!calls.contains("gsettings"), "{what}\n{calls}");
            assert!(!calls.contains("gnome-extensions"), "{what}\n{calls}");
            if unit == "snake" {
                assert!(!calls.contains(ENABLE_CABBIE), "{what}\n{calls}");
                assert!(!calls.contains(RESTART_CABBIE), "{what}\n{calls}");
            } else {
                assert!(calls.contains(RESTART_SNAKE), "{what}\n{calls}");
                assert!(calls.contains(ENABLE_CABBIE), "{what}\n{calls}");
            }
            // Every file was in place before the live steps.
            assert!(Path::new(&s.ext()).join("extension.js").is_file(), "{what}");
            assert!(s.builds_left().is_empty(), "{what}: the build dir goes");
        }
    }
}
