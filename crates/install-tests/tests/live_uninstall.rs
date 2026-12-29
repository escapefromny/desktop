//! install.sh uninstall run "live" against the scratch root and stubs:
//! the extension's reset first, then snake's and cabbie's units stopped,
//! and only then any file removed; every way systemd may answer. Nothing
//! here touches the machine (see support/mod.rs).

mod support;

use std::path::Path;
use std::process::Output;

use support::*;

fn show(unit: &str) -> String {
    format!("systemctl --user show --property=LoadState --property=ActiveState {unit}\n")
}

/// The extension steps every live uninstall starts with.
fn reset(s: &Scratch) -> String {
    format!(
        "gnome-extensions disable snake@escapefromny\ngjs -m {}/window-buttons/reset.js\n",
        s.ext()
    )
}

/// A machine with the old install, keys included.
fn installed(tag: &str) -> Scratch {
    let s = Scratch::new(tag);
    s.old_install(false, true);
    s
}

/// A systemctl stub where `unit` has no unit file and is `active`; its
/// plain `disable` fails as systemd's does. The other unit is loaded.
fn not_found(unit: &str, active: &str, stop_fails: bool) -> String {
    let stop = if stop_fails { "exit 1" } else { "exit 0" };
    format!(
        "case \"$*\" in *show*{unit}) printf 'LoadState=not-found\\nActiveState={active}\\n' ;; \
         *show*) printf 'LoadState=loaded\\nActiveState=active\\n' ;; \
         *'stop {unit}') {stop} ;; \
         *'disable {unit}') echo 'Failed to disable unit: Unit file {unit} does not exist.' >&2; exit 1 ;; esac"
    )
}

fn uninstall(s: &Scratch, shell: &str) -> Output {
    s.live_in(shell, &["uninstall"])
}

/// Nothing was removed: no `sudo rm`, the extension still there.
fn nothing_removed(s: &Scratch) {
    assert!(!s.calls().contains("sudo rm"), "{}", s.calls());
    assert!(Path::new(&s.ext()).join("stale.js").is_file());
}

#[test]
fn live_uninstall_resets_the_extension_and_stops_both_units_before_removing_anything() {
    for shell in SHELLS {
        let s = installed(&format!("un-{shell}"));
        let out = ok(&uninstall(&s, shell));
        let calls = s.calls();
        let (su, cu, se) = (s.sys(SNAKE_UNIT), s.sys(CABBIE_UNIT), s.sys(SNAKE_EXE));
        let (de, dn) = (s.sys(EFNY_DOCK_EXE), s.sys(DOCK_NEW));
        let (me, mn) = (s.sys(EFNY_MENUBAR_EXE), s.sys(MENUBAR_NEW));
        let (xe, xn) = (s.sys(EFNY_SETTINGS_EXE), s.sys(SETTINGS_NEW));
        let (hs, hn) = (s.sys(HAUK_SO), s.sys(HAUK_NEW));
        let (xd, ce) = (s.sys(SETTINGS_DESKTOP), s.sys(CABBIE_EXE));
        let rm_icons: String = SETTINGS_ICON_SIZES
            .iter()
            .map(|&sz| format!("sudo rm -f {}\n", s.sys(&settings_icon(sz))))
            .collect();
        let start = format!(
            "{}{}systemctl --user disable --now snake.service\n{}systemctl --user disable --now cabbie.service\n\
             sudo rm -f {su}\nsudo rm -f {cu}\nsystemctl --user daemon-reload\n\
             sudo rm -f {se}\nsudo rm -f {de} {dn}\nsudo rm -f {me} {mn}\n\
             sudo rm -f {xe} {xn} {xd}\n{rm_icons}sudo rm -f {hs} {hn}\nsudo rm -f {ce}\n",
            reset(&s),
            show("snake.service"),
            show("cabbie.service"),
        );
        assert!(calls.starts_with(&start), "{shell}\n{calls}");
        assert!(
            calls.ends_with("sudo udevadm control --reload\n"),
            "{shell}\n{calls}"
        );
        for path in [RULE, MODULES, MODPROBE] {
            assert!(
                calls.contains(&format!("sudo rm -f {}\n", s.sys(path))),
                "{shell} {path}"
            );
        }
        assert!(
            calls.contains(&format!("sudo rm -rf {}/keys\n", s.sys(SHARE))),
            "{calls}"
        );
        assert!(
            !Path::new(&s.ext()).exists(),
            "{shell}: the extension is removed, without sudo"
        );
        assert!(out.contains("\nuninstalled. "), "{shell}\n{out}");
    }
}

#[test]
fn live_uninstall_without_the_keys_leaves_cabbie_alone() {
    let s = Scratch::new("un-nokeys");
    s.old_install(false, false);
    ok(&uninstall(&s, "sh"));
    assert!(!s.calls().contains("cabbie"), "{}", s.calls());
    assert!(!s.calls().contains("udevadm"), "{}", s.calls());
}

#[test]
fn a_failed_reset_refuses_before_anything_is_stopped_or_removed() {
    let s = installed("un-reset-fails");
    s.stub_case("gjs", "echo 'reset failed: busy' >&2; exit 1");
    let out = uninstall(&s, "sh");
    refused(
        &out,
        1,
        "the window buttons' reset failed (above); nothing was removed",
    );
    assert!(stderr(&out).contains("reset failed: busy"));
    assert_eq!(s.calls(), reset(&s));
    nothing_removed(&s);
}

#[test]
fn an_extension_gnome_shell_cannot_disable_is_a_note_and_a_missing_reset_is_absent() {
    let s = installed("un-disable");
    s.stub_case("gnome-extensions", "exit 2");
    std::fs::remove_file(Path::new(&s.ext()).join("window-buttons/reset.js")).unwrap();
    let out = ok(&uninstall(&s, "sh"));
    assert!(
        out.contains(
            "note: gnome-extensions could not disable snake@escapefromny (above); continuing\n"
        ),
        "{out}"
    );
    assert!(
        out.contains(&format!("absent: {}/window-buttons/reset.js\n", s.ext())),
        "{out}"
    );
    assert!(!s.calls().contains("gjs"), "{}", s.calls());
}

#[test]
fn a_unit_systemd_does_not_know_and_that_is_stopped_is_disabled_on_a_best_effort_basis() {
    for unit in ["snake.service", "cabbie.service"] {
        for state in ["inactive", "failed", ""] {
            let s = installed(&format!("un-absent-{state}"));
            s.stub_case("systemctl", &not_found(unit, state, false));
            let out = uninstall(&s, "sh");
            let text = ok(&out);
            assert!(
                text.contains(&format!("absent: systemd has no unit file for {unit}\n")),
                "{text}"
            );
            assert!(
                text.contains(&format!("note: systemctl could not disable {unit}, as expected once its unit file is gone; continuing\n")),
                "{text}"
            );
            assert!(
                stderr(&out).contains(&format!("Unit file {unit} does not exist.")),
                "systemctl's message stays visible"
            );
            assert!(
                s.calls()
                    .contains(&format!("{}systemctl --user disable {unit}\n", show(unit))),
                "{unit} {state:?}\n{}",
                s.calls()
            );
            assert!(
                !s.calls().contains(&format!("stop {unit}")),
                "{}",
                s.calls()
            );
        }
    }
}

#[test]
fn a_unit_still_running_without_its_file_is_stopped_by_name() {
    for unit in ["snake.service", "cabbie.service"] {
        for state in [
            "active",
            "reloading",
            "refreshing",
            "activating",
            "deactivating",
            "maintenance",
        ] {
            for shell in SHELLS {
                let s = installed(&format!("un-orphan-{state}-{shell}"));
                s.stub_case("systemctl", &not_found(unit, state, false));
                ok(&uninstall(&s, shell));
                assert!(
                    s.calls().contains(&format!(
                        "{}systemctl --user stop {unit}\nsystemctl --user disable {unit}\n",
                        show(unit)
                    )),
                    "{unit} {state} {shell}\n{}",
                    s.calls()
                );
            }
        }
    }
}

#[test]
fn a_running_unit_without_its_file_that_will_not_stop_removes_nothing() {
    for unit in ["snake.service", "cabbie.service"] {
        let s = installed("un-orphan-stuck");
        s.stub_case("systemctl", &not_found(unit, "deactivating", true));
        refused(
            &uninstall(&s, "sh"),
            1,
            &format!("error: could not stop {unit}, which is deactivating; nothing was removed\n"),
        );
        assert!(
            s.calls()
                .ends_with(&format!("{}systemctl --user stop {unit}\n", show(unit)))
        );
        nothing_removed(&s);
    }
}

#[test]
fn an_unreachable_user_manager_removes_nothing() {
    let s = installed("un-nobus");
    s.stub_case("systemctl", "echo 'Failed to connect to bus' >&2; exit 1");
    let out = uninstall(&s, "sh");
    refused(
        &out,
        1,
        "error: cannot reach the user service manager (systemctl --user); nothing was removed\n",
    );
    assert!(stderr(&out).contains("Failed to connect to bus"));
    assert_eq!(s.calls(), format!("{}{}", reset(&s), show("snake.service")));
    nothing_removed(&s);
}

#[test]
fn a_unit_systemd_still_knows_that_will_not_stop_is_refused_strictly() {
    // masked, bad-setting and error all mean systemd has the unit, so the
    // plain `disable` and stop-by-name used for a missing unit file would
    // hide a failure; a systemctl that prints no LoadState is treated the
    // same way.
    for unit in ["snake.service", "cabbie.service"] {
        for load in [
            "LoadState=loaded\\n",
            "LoadState=masked\\n",
            "LoadState=bad-setting\\n",
            "LoadState=error\\n",
            "",
        ] {
            let s = installed("un-strict");
            s.stub_case(
                "systemctl",
                &format!(
                    "case \"$*\" in *show*{unit}) printf '{load}ActiveState=inactive\\n' ;; \
                     *show*) printf 'LoadState=loaded\\nActiveState=active\\n' ;; \
                     *'disable --now {unit}') exit 1 ;; esac"
                ),
            );
            refused(
                &uninstall(&s, "sh"),
                1,
                &format!(
                    "error: could not stop and disable {unit}; nothing was removed \
                     (if its unit file was deleted, run `systemctl --user daemon-reload` and try again)\n"
                ),
            );
            assert!(
                s.calls().ends_with(&format!(
                    "{}systemctl --user disable --now {unit}\n",
                    show(unit)
                )),
                "{unit} {load:?}: no stop by name, no plain disable\n{}",
                s.calls()
            );
            nothing_removed(&s);
        }
    }
}

#[test]
fn live_dry_run_uninstall_asks_the_user_manager_nothing() {
    let s = installed("un-dry");
    let out = ok(&s.live(&["uninstall", "--dry-run"]));
    for planned in [
        "+ gnome-extensions disable snake@escapefromny\n".to_owned(),
        format!("+ gjs -m {}/window-buttons/reset.js\n", s.ext()),
        "+ systemctl --user disable --now snake.service\n".to_owned(),
        "+ systemctl --user disable --now cabbie.service\n".to_owned(),
        format!("+ sudo rm -f {}\n", s.sys(CABBIE_EXE)),
        format!("+ rm -rf {}\n", s.ext()),
        "+ sudo udevadm control --reload\n".to_owned(),
    ] {
        assert!(out.contains(&planned), "missing {planned:?}\n{out}");
    }
    assert!(out.ends_with("dry run: nothing was changed.\n"), "{out}");
    assert_eq!(s.calls(), "");
    nothing_removed(&s);
}
