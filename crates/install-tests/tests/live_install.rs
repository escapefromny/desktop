//! install.sh run "live", without DESTDIR, against the scratch root: every
//! change to a system file goes through the `sudo` stub (which runs
//! nothing), every step on the running system through a recording stub.
//! The extension, the user's own, is really written into the scratch HOME.
//! The main flows run under dash and bash.

mod support;

use std::path::Path;

use support::*;

/// The run's build directory, from cargo's `--target-dir`.
fn build_dir(s: &Scratch) -> String {
    let line = s.builds().lines().next().unwrap().to_owned();
    let rest = line.split(" --target-dir ").nth(1).unwrap();
    rest.split(' ')
        .next()
        .unwrap()
        .trim_end_matches("/cargo")
        .to_owned()
}

#[test]
fn live_install_uses_sudo_for_system_files_then_runs_the_live_steps() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("live-{shell}"));
        let out = ok(&s.live_in(shell, &["install", "--with-keys"]));
        let (b, h) = (
            build_dir(&s),
            s.repo().join("install").canonicalize().unwrap(),
        );
        let h = h.display();
        let calls = s.calls();
        // The dock, menu bar and settings app first, each staged beside its path and renamed over it.
        let programs = format!(
            "sudo rm -f {dock_new}\n\
             sudo install -D -m 0755 {b}/cargo/release/efny-dock {dock_new}\n\
             sudo mv -fT {dock_new} {dock_exe}\n\
             sudo rm -f {bar_new}\n\
             sudo install -D -m 0755 {b}/cargo/release/efny-menubar {bar_new}\n\
             sudo mv -fT {bar_new} {bar_exe}\n\
             sudo rm -f {settings_new}\n\
             sudo install -D -m 0755 {b}/cargo/release/efny-settings {settings_new}\n\
             sudo mv -fT {settings_new} {settings_exe}\n\
             sudo install -D -m 0644 {h}/org.escapefromny.Settings.desktop {settings_desktop}\n",
            dock_new = s.sys(DOCK_NEW),
            dock_exe = s.sys(EFNY_DOCK_EXE),
            bar_new = s.sys(MENUBAR_NEW),
            bar_exe = s.sys(EFNY_MENUBAR_EXE),
            settings_new = s.sys(SETTINGS_NEW),
            settings_exe = s.sys(EFNY_SETTINGS_EXE),
            settings_desktop = s.sys(SETTINGS_DESKTOP),
        );
        assert!(calls.starts_with(&programs), "{shell}\n{calls}");
        let tail = format!(
            "sudo install -D -m 0755 {b}/cargo/release/snake {}\n\
             sudo install -D -m 0644 {h}/snake.service {}\n\
             sudo install -D -m 0755 {b}/cargo/release/cabbie {}\n\
             sudo install -D -m 0644 {h}/70-cabbie-input.rules {}\n\
             sudo install -D -m 0644 {h}/uinput.conf {}\n\
             sudo install -D -m 0644 {h}/hid-apple.conf {}\n",
            s.sys(SNAKE_EXE),
            s.sys(SNAKE_UNIT),
            s.sys(CABBIE_EXE),
            s.sys(RULE),
            s.sys(MODULES),
            s.sys(MODPROBE),
        );
        let live = format!(
            "sudo install -D -m 0644 {h}/cabbie.service {}\n\
             systemctl --user daemon-reload\n\
             systemctl --user enable snake.service\n\
             systemctl --user try-restart snake.service\n\
             sudo udevadm control --reload\n\
             sudo udevadm trigger --subsystem-match=input\n\
             sudo udevadm trigger --sysname-match=uinput\n\
             sudo modprobe uinput\n\
             systemctl --user enable cabbie.service\n\
             systemctl --user try-restart cabbie.service\n\
             gsettings set org.gnome.mutter overlay-key ''\n\
             gsettings set org.gnome.shell.keybindings toggle-overview ['<Shift><Control>space']\n\
             gnome-extensions enable snake@escapefromny\n\
             gsettings --schemadir {}/schemas set {SCHEMA} keyboard-enabled true\n",
            s.sys(CABBIE_UNIT),
            s.ext()
        );
        in_order(&calls, &[&tail, &format!("{}\n", s.sys(QUIRKS))]);
        assert!(calls.ends_with(&live), "{shell}\n{calls}");
        for name in ["menus", "accels", "borders", "keys"] {
            assert!(
                calls.contains(&format!(
                    "sudo mv {0}/.{name}.new {0}/{name}\n",
                    s.sys(SHARE)
                )),
                "{shell} {name}\n{calls}"
            );
        }
        assert!(
            calls.lines().all(|l| [
                "sudo ",
                "systemctl --user ",
                "gsettings set ",
                "gsettings --schemadir ",
                "gnome-extensions "
            ]
            .iter()
            .any(|p| l.starts_with(p))),
            "every change goes through sudo or a user step\n{calls}"
        );
        // The extension is the user's: written without sudo.
        assert!(
            Path::new(&s.ext()).join("extension.js").is_file(),
            "{shell}"
        );
        assert!(
            calls
                .lines()
                .filter(|l| l.contains(&s.ext()))
                .all(|l| l.starts_with("gsettings --schemadir ")),
            "{shell}\n{calls}"
        );
        assert!(
            out.contains("\ninstalled EscapeFromNY 0.2.0."),
            "{shell}\n{out}"
        );
        assert!(
            out.contains("cabbie.service was restarted if it was running; otherwise it starts at the next login"),
            "{shell}\n{out}"
        );
        assert!(!out.contains("keeps its old binary"), "{shell}\n{out}");
    }
}

#[test]
fn live_install_without_the_keys_restarts_snake_and_enables_the_extension() {
    let s = Scratch::new("live-nokeys");
    ok(&s.live(&["install"]));
    assert!(
        s.calls().ends_with(
            "systemctl --user daemon-reload\nsystemctl --user enable snake.service\n\
             systemctl --user try-restart snake.service\ngnome-extensions enable snake@escapefromny\n"
        ),
        "{}",
        s.calls()
    );
}

#[test]
fn a_failed_system_file_copy_stops_the_install() {
    let s = Scratch::new("live-fail");
    s.stub_case("sudo", "exit 1");
    let out = s.live(&["install"]);
    assert_ne!(out.status.code(), Some(0));
    assert!(
        !stdout(&out).contains("\ninstalled EscapeFromNY"),
        "{}",
        stdout(&out)
    );
    assert!(!s.calls().contains("systemctl"), "{}", s.calls());
    assert!(!Path::new(&s.ext()).exists());
    assert!(s.builds_left().is_empty());
}

#[test]
fn a_failed_enable_stops_the_install() {
    let s = Scratch::new("live-enable-fail");
    s.stub_case("systemctl", "case \"$*\" in *enable*) exit 1 ;; esac");
    let out = s.live(&["install"]);
    assert_ne!(out.status.code(), Some(0));
    assert!(
        !stdout(&out).contains("\ninstalled EscapeFromNY"),
        "{}",
        stdout(&out)
    );
    assert!(!s.calls().contains("try-restart"), "{}", s.calls());
}

#[test]
fn an_extension_gnome_shell_cannot_enable_yet_is_a_note() {
    let s = Scratch::new("live-ext-enable");
    s.stub_case(
        "gnome-extensions",
        "echo 'Extension “snake@escapefromny” does not exist' >&2; exit 2",
    );
    let out = s.live(&["install"]);
    let text = ok(&out);
    assert!(
        text.contains("note: gnome-extensions could not enable snake@escapefromny (above); log out and back in, then run `gnome-extensions enable snake@escapefromny`"),
        "{text}"
    );
    assert!(
        stderr(&out).contains("does not exist"),
        "its own message stays visible"
    );
}

#[test]
fn a_failed_extension_copy_puts_the_previous_one_back() {
    let s = Scratch::new("live-ext-copy");
    s.old_install(false, false);
    s.stub(
        "cp",
        &format!(
            "#!/bin/sh\ncase \"$*\" in *'{}'*) exit 1 ;; esac\nexec /usr/bin/cp \"$@\"\n",
            s.ext()
        ),
    );
    let out = s.live(&["install"]);
    refused(&out, 1, "copying the extension to ");
    refused(&out, 1, "failed; the previous one, if any, was put back");
    assert_eq!(read(&Path::new(&s.ext()).join("stale.js")), "// old\n");
    assert!(s.builds_left().is_empty());
}

#[test]
fn live_dry_run_plans_sudo_and_user_steps_but_runs_none() {
    let s = Scratch::new("live-dry");
    let out = ok(&s.live(&["install", "--with-keys", "--dry-run"]));
    for planned in [
        "+ sudo install -D -m 0644 ".to_owned(),
        format!(" {}\n", s.sys(RULE)),
        format!(" {}\n", s.sys(MODPROBE)),
        format!(" {}\n", s.sys(QUIRKS)),
        "+ sudo udevadm control --reload\n".into(),
        "+ sudo udevadm trigger --subsystem-match=input\n".into(),
        "+ sudo modprobe uinput\n".into(),
        "+ systemctl --user daemon-reload\n".into(),
        "+ systemctl --user enable snake.service\n".into(),
        "+ systemctl --user try-restart snake.service\n".into(),
        "+ systemctl --user enable cabbie.service\n+ systemctl --user try-restart cabbie.service\n"
            .into(),
        "would set: org.gnome.mutter overlay-key from 'Super_L' to ''\n".into(),
        "+ gnome-extensions enable snake@escapefromny\n".into(),
        format!(
            "+ sudo mv {}/.menus.new {}/menus\n",
            s.sys(SHARE),
            s.sys(SHARE)
        ),
    ] {
        assert!(out.contains(&planned), "missing {planned:?}\n{out}");
    }
    assert_eq!(
        s.calls(),
        "",
        "a dry run must not run sudo, systemctl, gnome-extensions or gsettings set"
    );
    assert_eq!(s.builds(), "");
    assert!(!Path::new(&s.ext()).exists());
    assert!(out.ends_with("dry run: nothing was changed.\n"), "{out}");
}
