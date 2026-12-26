//! The reverse lookup on the shipped tree, app by app: what an Apple
//! keyboard user presses for each accelerator the app listens for. Every
//! answer is replayed with `cabbie test` ([`reverse_common::check`]).

mod reverse_common;

use reverse_common::*;

#[test]
fn a_plain_gui_editor_gets_cmd_for_ctrl() {
    let live = live(&engine());
    check(
        &live,
        "gnome-text-editor",
        &[
            ("<Primary>w", "Cmd-W"),
            ("<Primary>c", "Cmd-C"),
            ("<Primary>v", "Cmd-V"),
            ("<Primary><Shift>z", "Cmd-Shift-Z"),
            ("<Primary><Shift>Z", "Cmd-Shift-Z"),
            ("<Control>question", "Cmd-Shift-SLASH"),
            ("F11", "F11"),
            ("<Primary>Page_Down", "Cmd-PAGEDOWN"),
            // The Ctrl role sends Super in GUI apps.
            ("<Super>w", "Ctrl-W"),
            // Cmd-Q is Alt-F4 everywhere, so Ctrl-Q has no chord.
            ("<Alt>F4", "Cmd-Q"),
            ("<Primary>q", ""),
            ("<Primary>Left", "Option-LEFT"),
            ("<Primary>BackSpace", "Option-BACKSPACE"),
            ("Home", "Cmd-LEFT"),
            ("Escape", "Cmd-DOT"),
        ],
    );
}

#[test]
fn terminals_copy_with_ctrl_shift_c_not_ctrl_c() {
    let live = live(&engine());
    for app in ["kitty", "gnome-terminal-server", "Alacritty"] {
        check(
            &live,
            app,
            &[
                ("<Primary><Shift>c", "Cmd-C"),
                ("<Primary><Shift>v", "Cmd-V"),
                ("<Primary><Shift>t", "Cmd-T"),
                ("<Primary><Shift>w", "Cmd-W"),
                // Ctrl-C itself is the interrupt, which macOS has on
                // Cmd-Dot; the physical Ctrl-C reaches the shell too, but
                // the Cmd chord ranks first.
                ("<Primary>c", "Cmd-DOT"),
                // Ctrl keys reach a terminal as Ctrl.
                ("<Primary>t", "Ctrl-T"),
                ("<Primary>v", "Ctrl-V"),
            ],
        );
    }
}

#[test]
fn the_sigint_preventer_copies_with_ctrl_insert() {
    let live = live(&engine());
    for app in ["org.gnome.Ptyxis", "konsole"] {
        check(
            &live,
            app,
            &[
                // Cmd-C is Ctrl-Insert here, so the terminal's Ctrl-Shift-C
                // (copy, or SIGINT with nothing selected) needs Shift too.
                ("<Primary>Insert", "Cmd-C"),
                ("<Primary><Shift>c", "Cmd-Shift-C"),
                ("<Primary><Shift>v", "Cmd-V"),
            ],
        );
    }
    // Other terminals: Cmd-C is the copy, Ctrl-Insert is itself.
    check(&live, "kitty", &[("<Primary>Insert", "Cmd-INSERT")]);
}

#[test]
fn editors_and_their_exceptions() {
    let live = live(&engine());
    check(
        &live,
        "code",
        &[
            ("<Primary>slash", "Cmd-SLASH"),
            ("<Primary>Insert", "Cmd-C"),
            ("<Primary><Shift>z", "Cmd-Shift-Z"),
            // VS Code is left out of Option word movement.
            ("<Primary>Left", ""),
            // The Escape key itself, not the general NumLock-as-Escape
            // keymap: both hold no modifiers.
            ("Escape", "ESC"),
        ],
    );
    check(&live, "kitty", &[("Escape", "ESC")]);
    // A per-app exception: GNOME Text Editor ignores Cmd-Slash.
    check(
        &live,
        "gnome-text-editor",
        &[("<Primary>slash", ""), ("<Primary>Left", "Option-LEFT")],
    );
}

#[test]
fn file_managers() {
    let live = live(&engine());
    check(
        &live,
        "org.gnome.Nautilus",
        &[
            // Nautilus swaps its view shortcuts to match Finder.
            ("<Primary>1", "Cmd-2"),
            ("<Primary>2", "Cmd-1"),
            // Cmd-F types Ctrl-F and disarms Enter-to-rename: it counts.
            ("<Primary>f", "Cmd-F"),
            ("<Alt>Up", "Cmd-UP"),
            // Enter renames (F2) while Enter-to-rename is armed, and the
            // keymap ranks before F2 passing through.
            ("F2", "ENTER"),
            ("Return", "Cmd-DOWN"),
            ("Delete", "Cmd-BACKSPACE"),
            ("<Alt>Left", "Cmd-LEFTBRACE"),
        ],
    );
}

#[test]
fn browsers() {
    let live = live(&engine());
    check(
        &live,
        "firefox",
        &[
            ("<Primary>t", "Cmd-T"),
            ("<Primary><Shift>t", "Cmd-Shift-T"),
            ("<Primary>l", "Cmd-L"),
            ("<Primary>Tab", "Ctrl-TAB"),
            // Firefox's tab numbers are Alt-n on Linux, on Cmd-n here.
            ("<Alt>1", "Cmd-1"),
            ("<Primary>1", ""),
            // Cmd-Comma opens the preferences with a macro: no chord.
            ("<Primary>comma", ""),
        ],
    );
    check(
        &live,
        "google-chrome",
        &[
            ("<Primary>t", "Cmd-T"),
            ("<Alt>Left", "Cmd-LEFTBRACE"),
            ("<Primary>comma", ""),
        ],
    );
}

#[test]
fn remote_clients_pass_keys_through_named_by_their_gui_role() {
    let live = live(&engine());
    let table = [
        ("<Primary>w", "Ctrl-W"),
        ("<Primary><Shift>z", "Ctrl-Shift-Z"),
        // The key that is Cmd sends Super, the Option key Alt.
        ("<Super>space", "Cmd-SPACE"),
        ("<Alt>F4", "Option-F4"),
        ("<Primary>KP_1", "Ctrl-KP1"),
        ("Escape", "ESC"),
    ];
    let accels: Vec<&str> = table.iter().map(|(a, _)| *a).collect();
    let got = cabbie_core::reverse::display_chords(&live, "", "org.remmina.Remmina", &accels);
    let want: Vec<&str> = table.iter().map(|(_, w)| *w).collect();
    assert_eq!(got, want);
}

#[test]
fn the_print_screen_key_is_named_print() {
    // With no desktop no keymap makes Print: the key labelled Print Screen
    // (kernel SYSRQ) is the answer, named PRINT.
    let live = live(&engine());
    check(
        &live,
        "gnome-text-editor",
        &[
            ("Print", "PRINT"),
            ("<Shift>Print", "Shift-PRINT"),
            ("<Primary>Print", "Cmd-PRINT"),
        ],
    );
}
