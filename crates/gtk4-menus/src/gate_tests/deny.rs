use super::*;

#[test]
fn every_denylisted_daemon_is_denied_by_exe_and_by_argv0() {
    let names = [
        ("gnome-shell", "gnome-shell"),
        ("gnome-shell-calendar-server", "gnome-shell"),
        ("gnome-shell-portal-helper", "gnome-shell"),
        ("mutter-x11-frames", "mutter"),
        ("gsd-xsettings", "gsd-"),
        ("gsd-media-keys", "gsd-"),
        ("xdg-desktop-portal", "xdg-desktop-portal"),
        ("xdg-desktop-portal-gnome", "xdg-desktop-portal"),
        ("xdg-desktop-portal-gtk", "xdg-desktop-portal"),
        ("xdg-document-portal", "xdg-document-portal"),
        ("xdg-permission-store", "xdg-permission-store"),
        ("goa-daemon", "goa-"),
        ("goa-identity-service", "goa-"),
        ("ibus-daemon", "ibus"),
        ("ibus-extension-gtk3", "ibus"),
        ("gnome-session-service", "gnome-session"),
        ("gdm-wayland-session", "gdm"),
        ("at-spi-bus-launcher", "at-spi"),
        ("evolution-source-registry", "evolution-"),
        ("gvfsd", "gvfs"),
        ("gvfs-udisks2-volume-monitor", "gvfs"),
        ("dconf-service", "dconf-service"),
        ("gnome-keyring-daemon", "gnome-keyring"),
        ("gcr-ssh-agent", "gcr-ssh-"),
        ("gcr-ssh-askpass", "gcr-ssh-"),
        ("gcr4-ssh-askpass", "gcr4-ssh-"),
        ("gcr-prompter", "gcr-prompter"),
        ("tracker-miner-fs-3", "tracker"),
        ("localsearch-3", "localsearch"),
    ];
    assert_eq!(
        names
            .iter()
            .map(|(_, r)| *r)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        DENY_PREFIXES.len(),
        "every rule covered"
    );
    for (name, rule) in names {
        let by_exe = id(&format!("/usr/libexec/{name}"), &["x"]);
        assert_eq!(
            run(&[HOME], &[], Some(&by_exe)),
            Decision::Denied {
                rule,
                name: name.into()
            },
            "exe {name}"
        );
        let by_argv0 = id(
            "/usr/bin/some-wrapper",
            &[&format!("/usr/libexec/{name}"), "--arg"],
        );
        assert_eq!(
            run(&[HOME], &[], Some(&by_argv0)),
            Decision::Denied {
                rule,
                name: name.into()
            },
            "argv0 {name}"
        );
    }
}

#[test]
fn deleted_executable_suffix_is_ignored() {
    let shell = id("/usr/bin/gnome-shell (deleted)", &["x"]);
    assert_eq!(
        run(&[HOME], &[], Some(&shell)),
        Decision::Denied {
            rule: "gnome-shell",
            name: "gnome-shell".into()
        }
    );
}

#[test]
fn names_that_merely_contain_a_denied_word_run() {
    for exe in [
        "/usr/bin/my-gnome-shell-tool",
        "/usr/bin/nautilus",
        "/usr/bin/gnome-calculator",
        "/usr/bin/xdg-open-gui",
        // gcr's certificate viewers are apps, not session services.
        "/usr/bin/gcr-viewer",
        "/usr/bin/gcr-viewer-gtk4",
    ] {
        assert_eq!(
            run(&[HOME], &[], Some(&id(exe, &[exe]))),
            Decision::Run,
            "{exe}"
        );
    }
}

#[test]
fn gjs_shell_services_are_denied() {
    let cases = [
        id(
            "/usr/bin/gjs-console",
            &[
                "/usr/bin/gjs",
                "-m",
                "/usr/share/gnome-shell/org.gnome.Shell.Notifications",
            ],
        ),
        id(
            "/usr/bin/gjs-console",
            &[
                "/usr/bin/gjs",
                "-m",
                "/usr/share/gnome-shell/org.gnome.ScreenSaver",
            ],
        ),
        id(
            "/usr/bin/gjs-console",
            &[
                "/usr/bin/gjs",
                "-m",
                "/usr/share/gnome-shell/org.gnome.Shell.Screencast",
            ],
        ),
        id(
            "/usr/bin/gjs-console",
            &[
                "/usr/bin/gjs",
                "-m",
                "/usr/share/gnome-shell/org.gnome.Shell.Extensions",
            ],
        ),
        id(
            "/usr/bin/gjs-console",
            &[
                "gjs",
                "/usr/share/gnome-shell/extensions/ding@rastersoft.com/app/ding.js",
                "-E",
            ],
        ),
        id(
            "/usr/bin/gjs-console",
            &[
                "gjs",
                "/home/u/.local/share/gnome-shell/extensions/x@y/helper.js",
            ],
        ),
    ];
    for c in &cases {
        assert_eq!(
            run(&[HOME], &[], Some(c)),
            Decision::Denied {
                rule: "gjs shell service",
                name: "gjs-console".into()
            },
            "{c:?}"
        );
    }
}

#[test]
fn gjs_apps_run() {
    let characters = id(
        "/usr/bin/gjs-console",
        &[
            "/usr/bin/gjs",
            "-m",
            "/usr/share/org.gnome.Characters/org.gnome.Characters",
        ],
    );
    assert_eq!(run(&[HOME], &[], Some(&characters)), Decision::Run);
    let fixture = id(
        "/usr/bin/gjs-console",
        &["gjs", "-m", "/work/tests/support/fixture.js"],
    );
    assert_eq!(run(&[HOME], &[], Some(&fixture)), Decision::Run);
}

#[test]
fn the_extensions_app_runs_though_its_script_is_under_gnome_shell() {
    // /usr/bin/gnome-extensions-app: `/usr/bin/gjs -m
    // /usr/share/gnome-shell/org.gnome.Extensions "$@"`.
    for argv in [
        &[
            "/usr/bin/gjs",
            "-m",
            "/usr/share/gnome-shell/org.gnome.Extensions",
        ][..],
        &[
            "/usr/bin/gjs",
            "-m",
            "/usr/share/gnome-shell/org.gnome.Extensions",
            "--gapplication-service",
        ],
    ] {
        let app = id("/usr/bin/gjs-console", argv);
        assert_eq!(run(&[HOME], &[], Some(&app)), Decision::Run, "{argv:?}");
    }
}

#[test]
fn shell_service_names_are_matched_exactly() {
    assert!(is_shell_service_script(
        "/usr/share/gnome-shell/org.gnome.ScreenSaver"
    ));
    assert!(is_shell_service_script(
        "/usr/share/gnome-shell/org.gnome.Shell.Notifications"
    ));
    assert!(is_shell_service_script(
        "/home/u/.local/share/gnome-shell/extensions/x@y/a.js"
    ));
    for arg in [
        "/usr/share/gnome-shell/org.gnome.Extensions",
        "/usr/share/gnome-shell/org.gnome.ScreenSaverX",
        "/usr/share/gnome-shell/org.gnome.Shell",
        "/usr/share/org.gnome.Shell.Notifications",
        "/usr/share/gnome-shell/",
        "-m",
        "",
    ] {
        assert!(!is_shell_service_script(arg), "{arg}");
    }
}

#[test]
fn a_shell_path_in_a_non_gjs_process_does_not_deny() {
    let editor = id(
        "/usr/bin/gnome-text-editor",
        &[
            "gnome-text-editor",
            "/usr/share/gnome-shell/extensions/x/extension.js",
        ],
    );
    assert_eq!(run(&[HOME], &[], Some(&editor)), Decision::Run);
}
