//! The reverse lookup for the GNOME Mac command keys and the screenshot
//! keys, on the shipped tree with an Apple keyboard: which chord the App
//! and Window menus show for the EscapeFromNY extension's quit-app,
//! hide-app and hide-others bindings, GNOME's minimize, the apps' own
//! close and preferences keys, and the screenshot keys. Every answer is
//! replayed with `cabbie test` ([`reverse_common::check`]).

mod reverse_common;

use cabbie_core::env::Environment;
use cabbie_core::reverse::Live;
use reverse_common::*;

const QUIT_APP: &str = "<Control><Alt><Super>q";
const HIDE_APP: &str = "<Control><Alt><Super>h";
const HIDE_OTHERS: &str = "<Control><Shift><Alt><Super>h";
const MINIMIZE: &str = "<Super>h";
/// GNOME's `logout` binding (media-keys), which opens the log-out dialog.
const LOG_OUT: &str = "<Control><Alt>Delete";

fn on(desktop: &str, distro: &str) -> Live {
    let mut e = engine();
    e.set_environment(Environment {
        desktop: desktop.into(),
        distro: distro.into(),
        desktop_version: Some(49),
    });
    live(&e)
}

fn gnome() -> Live {
    on("gnome", "ubuntu")
}

#[test]
fn gnome_gui_apps_show_the_mac_command_keys() {
    let live = gnome();
    for app in [
        "org.gnome.Nautilus",
        "gnome-text-editor",
        "org.gnome.TextEditor",
        "org.gnome.Calculator",
    ] {
        check(
            &live,
            app,
            &[
                (QUIT_APP, "Cmd-Q"),
                (HIDE_APP, "Cmd-H"),
                (HIDE_OTHERS, "Cmd-Option-H"),
                (MINIMIZE, "Cmd-M"),
                // Cmd-W keeps going to the app.
                ("<Primary>w", "Cmd-W"),
                ("<Primary>comma", "Cmd-COMMA"),
                // Cmd-Q no longer closes the window, so neither Ctrl-Q
                // nor Alt-F4 has a Cmd chord.
                ("<Primary>q", ""),
                ("<Alt>F4", "Option-F4"),
            ],
        );
    }
}

#[test]
fn gnome_nautilus_and_text_editor_by_app_id_and_wm_class() {
    let live = gnome();
    let accels = [
        QUIT_APP,
        HIDE_APP,
        HIDE_OTHERS,
        MINIMIZE,
        "<Primary>w",
        "<Primary>comma",
    ];
    let want = [
        "Cmd-Q",
        "Cmd-H",
        "Cmd-Option-H",
        "Cmd-M",
        "Cmd-W",
        "Cmd-COMMA",
    ];
    for (app_id, wm_class) in [
        ("org.gnome.Nautilus", "org.gnome.Nautilus"),
        ("org.gnome.Nautilus", "nautilus"),
        ("org.gnome.TextEditor", "gnome-text-editor"),
        ("org.gnome.TextEditor", "org.gnome.TextEditor"),
    ] {
        let got = cabbie_core::reverse::display_chords(&live, app_id, wm_class, &accels);
        assert_eq!(got, want, "{app_id} / {wm_class}");
    }
}

#[test]
fn gnome_terminals_get_the_same_command_keys() {
    let live = gnome();
    for app in ["kitty", "gnome-terminal-server", "org.gnome.Ptyxis"] {
        check(
            &live,
            app,
            &[
                (QUIT_APP, "Cmd-Q"),
                (HIDE_APP, "Cmd-H"),
                (HIDE_OTHERS, "Cmd-Option-H"),
                (MINIMIZE, "Cmd-M"),
                ("<Primary><Shift>w", "Cmd-W"),
            ],
        );
    }
}

#[test]
fn on_fedora_terminals_keep_cmd_h_as_minimize() {
    let live = on("gnome", "fedora");
    check(
        &live,
        "kitty",
        &[
            (QUIT_APP, "Cmd-Q"),
            // terminals.fedora-gnome sends Super-H from Cmd-H; Cmd-H ranks
            // before Cmd-M (same modifiers, the earlier keymap).
            (MINIMIZE, "Cmd-H"),
            // Nothing makes hide-app in a terminal there: Cmd-H is
            // minimize, and in terminals the Ctrl role sends Ctrl, not
            // Super.
            (HIDE_APP, ""),
            (HIDE_OTHERS, "Cmd-Option-H"),
        ],
    );
    // GUI apps on Fedora get GNOME's keys.
    check(
        &live,
        "org.gnome.Nautilus",
        &[
            (QUIT_APP, "Cmd-Q"),
            (HIDE_APP, "Cmd-H"),
            (MINIMIZE, "Cmd-M"),
        ],
    );
}

#[test]
fn on_manjaro_cmd_q_quits_the_app() {
    check(
        &on("gnome", "manjaro"),
        "org.gnome.Nautilus",
        // Super-Q (Manjaro's close window) is only the Ctrl role's Q now.
        &[(QUIT_APP, "Cmd-Q"), ("<Super>q", "Ctrl-Q")],
    );
}

#[test]
fn gnome_browsers_keep_their_own_cmd_q() {
    let live = gnome();
    for app in ["firefox", "brave-browser"] {
        check(
            &live,
            app,
            &[
                ("<Primary>q", "Cmd-Q"),
                // Only holding every role makes the quit-app binding there.
                (QUIT_APP, "Cmd-Option-Ctrl-Q"),
                (HIDE_APP, "Cmd-H"),
                (HIDE_OTHERS, "Cmd-Option-H"),
                (MINIMIZE, "Cmd-M"),
                ("<Primary>w", "Cmd-W"),
            ],
        );
    }
    check(
        &live,
        "google-chrome",
        &[
            ("<Alt>F4", "Cmd-Q"),
            (QUIT_APP, "Cmd-Option-Ctrl-Q"),
            (HIDE_APP, "Cmd-H"),
        ],
    );
}

#[test]
fn gnome_screenshot_keys() {
    let live = gnome();
    for app in ["gnome-text-editor", "kitty", "firefox"] {
        check(
            &live,
            app,
            &[
                // Shift-Cmd-4 and Shift-Cmd-5 both make Print; 4 is the
                // lower key code.
                ("Print", "Cmd-Shift-4"),
                ("<Shift>Print", "Cmd-Shift-3"),
            ],
        );
    }
}

#[test]
fn gnome_log_out_and_lock_keys() {
    // GNOME's `logout` and `screensaver` bindings, as the system menu asks
    // for them: Shift-Cmd-Q and Ctrl-Cmd-Q on Ubuntu and Fedora with GNOME,
    // in GUI apps and terminals alike.
    for distro in ["ubuntu", "fedora"] {
        let live = on("gnome", distro);
        for app in [
            "org.gnome.Nautilus",
            "gnome-text-editor",
            "kitty",
            "firefox",
        ] {
            check(
                &live,
                app,
                &[(LOG_OUT, "Cmd-Shift-Q"), ("<Super>l", "Cmd-Ctrl-Q")],
            );
        }
    }
    // GNOME elsewhere maps neither: Ctrl-Alt-Delete is only the roles on
    // the Delete key, and Super-L the Ctrl role's L in GUI apps.
    let arch = on("gnome", "arch");
    check(
        &arch,
        "org.gnome.Nautilus",
        &[(LOG_OUT, "Cmd-Option-DELETE"), ("<Super>l", "Ctrl-L")],
    );
    check(
        &arch,
        "kitty",
        &[(LOG_OUT, "Cmd-Option-DELETE"), ("<Super>l", "")],
    );
}

#[test]
fn other_desktops_keep_their_keys() {
    for live in [on("kde", "neon"), on("", "")] {
        let desktop = live.env.desktop.clone();
        check(
            &live,
            "gnome-text-editor",
            &[
                // No keymap makes these: every role held does.
                (QUIT_APP, "Cmd-Option-Ctrl-Q"),
                (HIDE_APP, "Cmd-Option-Ctrl-H"),
                // The Ctrl role sends Super in GUI apps.
                (MINIMIZE, "Ctrl-H"),
                ("<Alt>F4", "Cmd-Q"),
                ("<Primary>w", "Cmd-W"),
            ],
        );
        check(
            &live,
            "kitty",
            &[(QUIT_APP, ""), ("<Primary><Shift>w", "Cmd-W")],
        );
        check(&live, "firefox", &[("<Primary>q", "Cmd-Q")]);
        if desktop.is_empty() {
            // No desktop maps a screenshot key: the Print Screen key itself.
            check(
                &live,
                "gnome-text-editor",
                &[("Print", "PRINT"), ("<Shift>Print", "Shift-PRINT")],
            );
        } else {
            check(
                &live,
                "gnome-text-editor",
                &[
                    ("Print", "Cmd-Shift-5"),
                    ("<Shift>Print", "Cmd-Shift-3"),
                    ("<Shift><Super>Print", "Cmd-Shift-4"),
                ],
            );
        }
    }
}

#[test]
fn remote_clients_pass_the_command_keys_through() {
    let live = gnome();
    let accels = [QUIT_APP, HIDE_APP, MINIMIZE, "<Super>q", "Print"];
    let got = cabbie_core::reverse::display_chords(&live, "", "org.remmina.Remmina", &accels);
    assert_eq!(
        got,
        [
            "Cmd-Option-Ctrl-Q",
            "Cmd-Option-Ctrl-H",
            "Cmd-H",
            "Cmd-Q",
            "PRINT"
        ]
    );
}
