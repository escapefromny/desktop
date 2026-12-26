//! The Mac command keys and screenshot keys on each desktop, played
//! against the shipped tree: on GNOME, Cmd-Q, Cmd-H and Option-Cmd-H reach
//! the EscapeFromNY extension's quit-app, hide-app and hide-others
//! bindings, Cmd-M is GNOME's minimize and Shift-Cmd-4 its screenshot UI
//! (KDE's Shift-Cmd-4 is Spectacle's region capture); where Ctrl-Cmd-Q
//! locks the screen, Shift-Cmd-Q opens GNOME's log-out dialog; apps and
//! contexts with their own mappings, and other desktops, keep theirs.

mod support;

use cabbie_core::probe::Scenario;
use support::{outputs, run, scenario};

const QUIT_APP: &str = "Ctrl-Alt-Super-Q";
const HIDE_APP: &str = "Ctrl-Alt-Super-H";
const HIDE_OTHERS: &str = "Ctrl-Alt-Shift-Super-H";
const MINIMIZE: &str = "Super-H";
/// GNOME's `logout` binding, which opens the log-out dialog.
const LOG_OUT: &str = "Ctrl-Alt-DELETE";

/// The chords checked, in the order of each row's outputs.
const CHORDS: [&str; 11] = [
    "Cmd-Q",
    "Cmd-H",
    "Option-Cmd-H",
    "Cmd-M",
    "Cmd-W",
    "Shift-Cmd-3",
    "Shift-Cmd-4",
    "Shift-Cmd-5",
    "Shift-Option-Cmd-H",
    "Ctrl-Cmd-Q",
    "Shift-Cmd-Q",
];

fn on(app: &str, desktop: &str, distro: &str) -> Scenario {
    let mut s = scenario(app);
    s.env.desktop = desktop.into();
    s.env.distro = distro.into();
    s
}

/// Plays every chord of [`CHORDS`] for each app on `desktop`/`distro` and
/// checks each output against `row`: one output per chord, separated by
/// ` | `, with `_` for no output.
#[track_caller]
fn check(desktop: &str, distro: &str, apps: &[&str], row: &str) {
    let want: Vec<&str> = row
        .split(" | ")
        .map(|w| if w == "_" { "" } else { w })
        .collect();
    assert_eq!(want.len(), CHORDS.len(), "{row}");
    let mut wrong = Vec::new();
    for app in apps {
        for (chord, want) in CHORDS.iter().zip(&want) {
            let got = outputs(&run(on(app, desktop, distro), &[chord])).remove(0);
            if got != *want {
                wrong.push(format!(
                    "{desktop}/{distro} {app}: {chord} gave {got:?}, want {want:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

const GUI_APPS: &[&str] = &[
    "org.gnome.Calculator",
    "org.gnome.Nautilus",
    "gnome-text-editor",
    "code",
];
const TERMINALS: &[&str] = &[
    "gnome-terminal",
    "kitty",
    "org.gnome.Ptyxis",
    "xfce4-terminal",
];
const REMOTES: &[&str] = &["org.remmina.Remmina", "virt-manager"];

/// GNOME's command and screenshot keys, then Cmd-W, Shift-Cmd-3..5 and
/// Shift-Option-Cmd-H; `{w}` is Cmd-W's output and `{lock}` Ctrl-Cmd-Q's.
/// Shift-Cmd-Q logs out where Ctrl-Cmd-Q locks the screen, and is the role
/// defaults (Ctrl-Shift-Q) elsewhere.
fn gnome_row(w: &str, lock: &str) -> String {
    let logout = if lock == "Super-L" {
        LOG_OUT
    } else {
        "Ctrl-Shift-Q"
    };
    format!(
        "{QUIT_APP} | {HIDE_APP} | {HIDE_OTHERS} | {MINIMIZE} | {w} | Shift-PRINT | PRINT \
         | PRINT | Ctrl-Alt-Shift-H | {lock} | {logout}"
    )
}

#[test]
fn gnome_gui_apps() {
    for distro in ["ubuntu", "fedora", "manjaro", "arch", ""] {
        // Ctrl-Cmd-Q locks the screen on Ubuntu and Fedora and is the
        // role defaults elsewhere: Cmd-Q's rows never take it.
        let lock = match distro {
            "ubuntu" | "fedora" => "Super-L",
            _ => "Ctrl-Super-Q",
        };
        check("gnome", distro, GUI_APPS, &gnome_row("Ctrl-W", lock));
    }
}

#[test]
fn gnome_terminals() {
    for distro in ["ubuntu", "manjaro", "arch"] {
        let lock = if distro == "ubuntu" {
            "Super-L"
        } else {
            "Ctrl-Q"
        };
        check("gnome", distro, TERMINALS, &gnome_row("Ctrl-Shift-W", lock));
    }
    // terminals.fedora-gnome keeps Cmd-H as minimize in terminals.
    let fedora = gnome_row("Ctrl-Shift-W", "Super-L").replacen(HIDE_APP, MINIMIZE, 1);
    check("gnome", "fedora", TERMINALS, &fedora);
}

#[test]
fn gnome_browsers_and_editors_keep_their_own_keys() {
    let row = gnome_row("Ctrl-W", "Super-L");
    for (app, quit) in [
        ("firefox", "Ctrl-Q"),
        ("brave-browser", "Ctrl-Q"),
        ("google-chrome", "Alt-F4"),
    ] {
        check("gnome", "ubuntu", &[app], &row.replacen(QUIT_APP, quit, 1));
    }
    // Sublime Text ignores Cmd-H; JetBrains closes a tab with Ctrl-F4.
    let sublime = row.replacen(HIDE_APP, "_", 1);
    check("gnome", "ubuntu", &["sublime_text"], &sublime);
    let jetbrains = row.replacen("Ctrl-W", "Ctrl-F4", 1);
    check("gnome", "ubuntu", &["jetbrains-idea"], &jetbrains);
}

#[test]
fn remote_clients_get_the_keys_unchanged_on_every_desktop() {
    for desktop in ["gnome", "kde", ""] {
        let row = "Q | H | H | M | W | 3 | 4 | 5 | H | Q | Q";
        check(desktop, "ubuntu", REMOTES, row);
    }
}

#[test]
fn other_desktops_are_unchanged() {
    for (desktop, distro, apps, row) in [
        (
            "",
            "",
            GUI_APPS,
            "Alt-F4 | _ | Ctrl-Alt-H | Ctrl-M | Ctrl-W | Ctrl-Shift-3 | Ctrl-Shift-4 \
             | Ctrl-Shift-5 | Ctrl-Alt-Shift-H | Ctrl-Super-Q \
             | Ctrl-Shift-Q",
        ),
        (
            "kde",
            "arch",
            GUI_APPS,
            "Alt-F4 | Super-PAGEDOWN | Ctrl-Alt-H | Ctrl-M | Ctrl-W | Shift-PRINT \
             | Shift-Super-PRINT | PRINT | Ctrl-Alt-Shift-H | Ctrl-Super-Q \
             | Ctrl-Shift-Q",
        ),
        (
            "kde",
            "arch",
            &["firefox"],
            "Ctrl-Q | Super-PAGEDOWN | Ctrl-Alt-H | Ctrl-M | Ctrl-W | Shift-PRINT \
             | Shift-Super-PRINT | PRINT | Ctrl-Alt-Shift-H | Ctrl-Super-Q \
             | Ctrl-Shift-Q",
        ),
        (
            "xfce",
            "debian",
            GUI_APPS,
            "Alt-F4 | Alt-F9 | Ctrl-Alt-H | Ctrl-M | Ctrl-W | PRINT | Alt-PRINT \
             | Shift-PRINT | Ctrl-Alt-Shift-H | Ctrl-Super-Q \
             | Ctrl-Shift-Q",
        ),
        (
            "pop",
            "pop",
            GUI_APPS,
            "Super-Q | Super-H | Ctrl-Alt-H | Ctrl-M | Ctrl-W | Ctrl-Shift-3 \
             | Ctrl-Shift-4 | Ctrl-Shift-5 | Ctrl-Alt-Shift-H | Ctrl-Super-Q \
             | Ctrl-Shift-Q",
        ),
    ] {
        check(desktop, distro, apps, row);
    }
}

#[test]
fn dialogs_keep_cmd_w_and_take_the_gnome_command_keys() {
    let dialog = |app: &str, title: &str, distro: &str| {
        let mut s = on(app, "gnome", distro);
        s.focus.title = title.into();
        s
    };
    let emit = |s: Scenario, chord: &str| outputs(&run(s, &[chord])).remove(0);
    // Nautilus's Preferences closes with Escape; gnome-control-center's
    // dialogs as a window (Super-Q on Manjaro GNOME, Alt-F4 elsewhere).
    let prefs = || dialog("org.gnome.Nautilus", "Preferences", "ubuntu");
    assert_eq!(emit(prefs(), "Cmd-W"), "ESC");
    assert_eq!(emit(prefs(), "Cmd-Q"), QUIT_APP);
    assert_eq!(emit(prefs(), "Cmd-M"), MINIMIZE);
    let panel = |distro| dialog("gnome-control-center", "Wi-Fi", distro);
    assert_eq!(emit(panel("manjaro"), "Cmd-W"), "Super-Q");
    assert_eq!(emit(panel("ubuntu"), "Cmd-W"), "Alt-F4");
    assert_eq!(emit(panel("manjaro"), "Cmd-Q"), QUIT_APP);
}

#[test]
fn diagnostics_keep_shift_option_cmd_h() {
    // Option-Cmd-H is hide-others; with Shift it is still the diagnostics
    // multitap, whose single tap passes through.
    for app in ["org.gnome.Calculator", "kitty"] {
        let mut s = on(app, "gnome", "ubuntu");
        s.taps = 2;
        assert_eq!(
            outputs(&run(s, &["Shift-Option-Cmd-H"])).remove(0),
            "builtin(diagnostics)",
            "{app}"
        );
    }
}
