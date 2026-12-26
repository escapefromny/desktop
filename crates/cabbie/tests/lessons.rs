//! The lessons the defaults must keep (keys-defaults.md, "Lessons the
//! defaults must keep", and keys-inventory/lessons.md): one named test per
//! lesson, so a regression shows up by name. Each test is the case
//! lessons.md gives for its lesson, played against the shipped tree.

mod support;

use std::time::Duration;

use cabbie_core::OutEvent;
use cabbie_core::probe::Scenario;
use support::{Driver, option_emitted_within, outputs, run, scenario, set, state};

/// The output of one step.
fn emit(s: Scenario, step: &str) -> String {
    outputs(&run(s, &[step])).remove(0)
}

fn titled(app: &str, title: &str) -> Scenario {
    let mut s = scenario(app);
    s.focus.title = title.into();
    s
}

fn on_desktop(app: &str, desktop: &str) -> Scenario {
    let mut s = scenario(app);
    s.env.desktop = desktop.into();
    s
}

#[test]
fn lesson_thunderbird_cmd_delete_compose_only() {
    let compose = titled("thunderbird", "Write: (no subject)");
    assert_eq!(emit(compose, "Cmd-Delete"), "Shift-END, DELETE");
    // In the message list Shift-End, Delete would delete every message to
    // the end of the folder, so there is no row and the role default runs.
    let list = titled("thunderbird", "Inbox - Mozilla Thunderbird");
    assert_eq!(emit(list, "Cmd-Delete"), "Ctrl-DELETE");
}

#[test]
fn lesson_cmd_backspace_per_app_family() {
    let compose = titled("thunderbird", "Write: (no subject)");
    assert_eq!(emit(compose, "Cmd-Backspace"), "Shift-HOME, BACKSPACE");
    assert_eq!(
        emit(scenario("firefox"), "Cmd-Backspace"),
        "Shift-HOME, BACKSPACE"
    );
    assert_eq!(
        emit(scenario("code"), "Cmd-Backspace"),
        "Shift-HOME, DELETE"
    );
    assert_eq!(
        emit(scenario("org.gnome.Calculator"), "Cmd-Backspace"),
        "Ctrl-Shift-BACKSPACE"
    );
    assert_eq!(emit(scenario("gnome-terminal"), "Cmd-Backspace"), "Ctrl-U");
}

#[test]
fn lesson_sigint_copy() {
    assert_eq!(emit(scenario("org.gnome.Ptyxis"), "Cmd-C"), "Ctrl-INSERT");
    assert_eq!(emit(scenario("org.kde.konsole"), "Cmd-C"), "Ctrl-INSERT");
    assert_eq!(emit(scenario("gnome-terminal"), "Cmd-C"), "Ctrl-Shift-C");
}

#[test]
fn lesson_vscode_copy() {
    assert_eq!(emit(scenario("code"), "Cmd-C"), "Ctrl-INSERT");
}

#[test]
fn lesson_vscode_alt_menu() {
    assert_eq!(emit(scenario("code"), "Option-Left"), "Alt-F19, Ctrl-LEFT");
    assert_eq!(
        emit(scenario("code"), "Option-Right"),
        "Alt-F19, Ctrl-RIGHT"
    );
    assert_eq!(
        emit(scenario("code"), "Shift-Option-Left"),
        "Alt-F19, Ctrl-Shift-LEFT"
    );
    assert_eq!(
        emit(scenario("code"), "Shift-Option-Right"),
        "Alt-F19, Ctrl-Shift-RIGHT"
    );
}

#[test]
fn lesson_vscode_real_ctrl() {
    assert_eq!(emit(scenario("code"), "Ctrl-C"), "Ctrl-C");
    assert_eq!(emit(scenario("code"), "Ctrl-X"), "Ctrl-X");
    // Elsewhere in GUI apps physical Ctrl is Super.
    assert_eq!(emit(scenario("org.gnome.Calculator"), "Ctrl-C"), "Super-C");
}

#[test]
fn lesson_firefox_tab_numbers() {
    for n in 1..=9 {
        assert_eq!(
            emit(scenario("firefox"), &format!("Cmd-{n}")),
            format!("Alt-{n}")
        );
    }
}

#[test]
fn lesson_firefox_shift_zoom() {
    assert_eq!(emit(scenario("firefox"), "Shift-Cmd-Minus"), "");
    assert_eq!(emit(scenario("firefox"), "Shift-Cmd-Equal"), "");
}

#[test]
fn lesson_firefox_suspend() {
    // Gecko focuses its menu bar on a bare Alt press and release, so a lone
    // Option is held back for 1 s in Firefox and goes out at once elsewhere
    // (settings.md, settings/suspend-firefox and settings/suspend-global).
    assert!(!option_emitted_within(
        "firefox",
        Duration::from_millis(500)
    ));
    assert!(option_emitted_within(
        "firefox",
        Duration::from_millis(1001)
    ));
    assert!(option_emitted_within(
        "org.gnome.Calculator",
        Duration::ZERO
    ));
}

#[test]
fn lesson_cmd_h() {
    // Ctrl-H would open Replace in VSCode, so with no desktop that
    // minimizes, Cmd-H emits nothing.
    assert_eq!(emit(scenario("org.gnome.Calculator"), "Cmd-H"), "");
    assert_eq!(emit(scenario("code"), "Cmd-H"), "");
    // GNOME hides the app with the EscapeFromNY extension's hide-app
    // binding.
    let gnome = on_desktop("org.gnome.Calculator", "gnome");
    assert_eq!(emit(gnome, "Cmd-H"), "Ctrl-Alt-Super-H");
}

#[test]
fn lesson_cmd_q() {
    assert_eq!(emit(scenario("org.gnome.Calculator"), "Cmd-Q"), "Alt-F4");
    assert_eq!(emit(scenario("firefox"), "Cmd-Q"), "Ctrl-Q");
    assert_eq!(emit(scenario("google-chrome"), "Cmd-Q"), "Alt-F4");
    assert_eq!(emit(scenario("brave-browser"), "Cmd-Q"), "Ctrl-Q");
    // On GNOME, Cmd-Q is the extension's quit-app binding, and the
    // browsers' own rows still come first.
    let gnome = |app| on_desktop(app, "gnome");
    assert_eq!(
        emit(gnome("org.gnome.Calculator"), "Cmd-Q"),
        "Ctrl-Alt-Super-Q"
    );
    assert_eq!(emit(gnome("firefox"), "Cmd-Q"), "Ctrl-Q");
    assert_eq!(emit(gnome("google-chrome"), "Cmd-Q"), "Alt-F4");
    assert_eq!(emit(gnome("brave-browser"), "Cmd-Q"), "Ctrl-Q");
}

#[test]
fn lesson_option_tab() {
    assert_eq!(emit(scenario("org.gnome.Calculator"), "Option-Tab"), "");
    assert_eq!(emit(scenario("gnome-terminal"), "Option-Tab"), "");
}

#[test]
fn lesson_menu_macro_pacing() {
    assert_eq!(
        emit(scenario("krusader"), "Cmd-Backspace"),
        "DELETE, sleep(500), TAB, sleep(500), ENTER"
    );
    assert_eq!(
        emit(scenario("pcmanfm-qt"), "Cmd-1"),
        "Alt-V, sleep(100), V, sleep(100), I"
    );
    assert_eq!(
        emit(scenario("vivaldi-stable"), "Cmd-Comma"),
        "F10, sleep(200), S"
    );
    // SpaceFM's one menu macro has no pause (lessons.md; gaps.md S7).
    assert_eq!(emit(scenario("spacefm"), "Cmd-Comma"), "Alt-V, P");
    // The pauses reach the output stream as pauses, between the keys they
    // separate, when typed on the physical keyboard.
    let mut d = Driver::new(&scenario("krusader"));
    d.press("LEFTMETA");
    d.tap("BACKSPACE");
    d.release("LEFTMETA");
    d.flush();
    let sleeps: Vec<Duration> = d
        .take_events()
        .into_iter()
        .filter_map(|e| match e {
            OutEvent::Sleep(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(sleeps, [Duration::from_millis(500); 2]);
}

#[test]
fn lesson_jdownloader_title() {
    // After an auto-update JDownloader can report class java-lang-Thread.
    let s = titled("java-lang-Thread", "JDownloader 2");
    assert_eq!(emit(s, "Cmd-Comma"), "Ctrl-P");
}

#[test]
fn lesson_dolphin_new_folder() {
    let mut kf5 = on_desktop("dolphin", "kde");
    kf5.env.desktop_version = Some(5);
    assert_eq!(emit(kf5, "Shift-Cmd-N"), "F10");
    let mut kf6 = on_desktop("dolphin", "kde");
    kf6.env.desktop_version = Some(6);
    assert_eq!(emit(kf6, "Shift-Cmd-N"), "Ctrl-Shift-N");
}

#[test]
fn lesson_tty() {
    for n in 1..=7 {
        let want = format!("Ctrl-Alt-F{n}");
        let step = format!("Ctrl-Cmd-F{n}");
        assert_eq!(emit(scenario("org.gnome.Calculator"), &step), want);
        assert_eq!(emit(scenario("gnome-terminal"), &step), want);
    }
}

#[test]
fn lesson_terminal_input_source() {
    let s = on_desktop("gnome-terminal", "gnome");
    assert_eq!(emit(s, "Ctrl-Space"), "Super-SPACE");
}

#[test]
fn lesson_level3_wins() {
    let mut s = scenario("sublime_text");
    s.keyboard = Scenario::keyboard("ibm").unwrap();
    assert_eq!(emit(s.clone(), "Option-C"), "AltGr-C");
    s.features
        .push(Scenario::feature("level3_left_alt=off").unwrap());
    assert_eq!(emit(s, "Option-C"), "Ctrl-C");
}

#[test]
fn lesson_optchars_terminal() {
    let mut s = scenario("gnome-terminal");
    set(&mut s, "option_chars=us");
    assert_eq!(emit(s, "Option-E"), "Alt-E");
}

#[test]
fn lesson_terminal_precedence() {
    // lessons.md: the sway Cmd-Q pair, whose terminal and desktop rows
    // differ. In a terminal the terminal row wins.
    assert_eq!(
        emit(on_desktop("gnome-terminal", "sway"), "Cmd-Q"),
        "Ctrl-Shift-Q"
    );
    assert_eq!(
        emit(on_desktop("org.gnome.Calculator", "sway"), "Cmd-Q"),
        "Ctrl-Q"
    );
    // With terminal_ergo off the desktop row applies in the terminal too.
    let mut no_ergo = on_desktop("gnome-terminal", "sway");
    no_ergo
        .features
        .push(Scenario::feature("terminal_ergo=off").unwrap());
    assert_eq!(emit(no_ergo, "Cmd-Q"), "Ctrl-Q");
}

#[test]
fn lesson_numpad_clear() {
    let mut forced = scenario("org.gnome.Calculator");
    set(&mut forced, "forced_numpad=true");
    assert_eq!(emit(forced.clone(), "NumLock"), "ESC");
    assert_eq!(emit(forced, "keys:KP0"), "0");
    let mut plain = scenario("org.gnome.Calculator");
    set(&mut plain, "forced_numpad=false");
    assert_eq!(emit(plain, "NumLock"), "NUMLOCK");
}

#[test]
fn lesson_dialog_close_rearm() {
    for (app, title, want) in [
        ("org.gnome.Nautilus", "Preferences", "ESC"),
        ("gnome-control-center", "Displays", "Alt-F4"),
    ] {
        let mut s = titled(app, title);
        s.state.push(("enter_rename".into(), "false".into()));
        let before = run(s.clone(), &[]);
        assert_eq!(state(&before, "enter_rename"), "false", "{app}: disarmed");
        let r = run(s, &["Cmd-W"]);
        assert_eq!(outputs(&r), [want], "{app}");
        assert_eq!(state(&r, "enter_rename"), "true", "{app}: re-armed");
    }
}
