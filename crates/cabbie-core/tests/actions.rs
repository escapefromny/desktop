//! Every action form through the engine, as output streams.

mod common;

use cabbie_config::Builtin;
use cabbie_core::{Effect, OutEvent, Source};
use common::*;

const APP: &str = "org.gnome.Calculator";
const STATES: &str = "[state.flag]\ndefault = true\n[state.dk]\ndefault = \"é\"\n";

/// The output of `Cmd-A` when the only entry is `"Cmd-A" = <action>`,
/// with `extra` settings.
fn run_with(action: &str, extra: &str) -> Vec<String> {
    let settings = format!("{extra}{STATES}");
    let cfg = config(&[
        ("settings.toml", &settings),
        (
            "keymaps/t.toml",
            &keymap("t", "{}", &format!("\"Cmd-A\" = {action}")),
        ),
    ]);
    out1(&cfg, APP, "Cmd-A")
}

fn run(action: &str) -> Vec<String> {
    run_with(action, "")
}

#[test]
fn chords() {
    assert_eq!(run("\"Ctrl-Shift-T\""), ["Ctrl-Shift-T"]);
    assert_eq!(run("\"Enter\""), ["ENTER"]);
    assert_eq!(run("\"AltGr-E\""), ["AltGr-E"]);
    assert_eq!(
        run("\"Super-Ctrl-Alt-Shift-F5\""),
        ["Ctrl-Alt-Shift-Super-F5"]
    );
}

#[test]
fn a_chord_is_synthetic_with_exact_modifiers() {
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Cmd-A\" = \"Alt-B\""),
    )]);
    let r = probe(&cfg, APP, &["keys:LEFTMETA+A"]);
    assert_eq!(r.steps[0].events, ["+LEFTALT*", "+B*", "-B*", "-LEFTALT*"]);
}

#[test]
fn sequences_and_sleeps() {
    assert_eq!(
        run("[\"Ctrl-T\", { sleep_ms = 50 }, [\"A\", \"B\"], \"Shift-C\"]"),
        ["Ctrl-T", "sleep(50)", "A", "B", "Shift-C"]
    );
}

#[test]
fn a_sleep_rests_the_modifiers_first() {
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Cmd-A\" = [\"Ctrl-B\", { sleep_ms = 10 }]"),
    )]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTMETA").down(KBD, "A");
    let events = rig.take_events();
    let sleep = events
        .iter()
        .position(|e| matches!(e, OutEvent::Sleep(_)))
        .expect("a sleep");
    assert_eq!(rig.engine.output_down().count(), 0);
    assert!(
        matches!(events[sleep - 1], OutEvent::Key { key, .. } if key == cabbie_config::Key::LEFTCTRL),
        "Ctrl is released before the sleep: {events:?}"
    );
    rig.up(KBD, "A").up(KBD, "LEFTMETA");
    assert!(rig.take().is_empty(), "nothing on release");
}

#[test]
fn bind_emits_its_chord() {
    // How long Alt stays held is in bind.rs.
    assert_eq!(run("{ bind = \"Alt-Tab\" }"), ["Alt-TAB"]);
}

#[test]
fn text_types_us_keystrokes() {
    assert_eq!(
        run("{ text = \"Hi!\\n\" }"),
        ["Shift-H", "I", "Shift-1", "ENTER"]
    );
    assert_eq!(run("{ text = \"$$x\" }"), ["Shift-4", "X"]);
}

#[test]
fn unicode_types_ibus_entry() {
    assert_eq!(
        run("{ unicode = \"é\" }"),
        ["Ctrl-Shift-U", "E", "9", "SPACE"]
    );
    assert_eq!(
        run("{ unicode = \"😀\" }"),
        ["Ctrl-Shift-U", "1", "F", "6", "0", "0", "SPACE"]
    );
}

#[test]
fn text_and_unicode_read_state() {
    assert_eq!(
        run("{ unicode = \"$dk\" }"),
        ["Ctrl-Shift-U", "E", "9", "SPACE"]
    );
    // A character with no US keystroke is typed as `?`.
    assert_eq!(run("{ text = \"$dk\" }"), ["Shift-SLASH"]);
}

#[test]
fn ignore_and_pass() {
    assert!(run("\"ignore\"").is_empty());
    assert_eq!(run("\"pass\""), ["Ctrl-A"]);
}

#[test]
fn set_and_latch_emit_their_branches() {
    assert!(run("{ set = \"flag\", value = false }").is_empty());
    let latch = "{ latch = \"flag\", on = \"F1\", off = \"F2\", then = \"toggle\" }";
    let settings = STATES;
    let cfg = config(&[
        ("settings.toml", settings),
        (
            "keymaps/t.toml",
            &keymap("t", "{}", &format!("\"Cmd-A\" = {latch}")),
        ),
    ]);
    let r = probe(&cfg, APP, &["Cmd-A", "Cmd-A", "Cmd-A"]);
    assert_eq!(outputs(&r), [["F1"], ["F2"], ["F1"]]);
    let shown = r.to_string();
    assert!(
        shown.ends_with("state: dk = \"é\"\nstate: flag = false\n"),
        "{shown}"
    );
    let keep = "{ latch = \"flag\", on = \"F1\", off = \"F2\", then = \"keep\" }";
    assert_eq!(run(keep), ["F1"]);
}

#[test]
fn a_latch_can_pass() {
    let latch = "{ latch = \"flag\", on = \"pass\", off = \"F2\", then = \"keep\" }";
    assert_eq!(run(latch), ["Ctrl-A"]);
}

#[test]
fn multitap_with_one_tap_fires_the_first_action() {
    assert_eq!(run("{ multitap = [\"F1\", \"F2\"] }"), ["F1"]);
}

#[test]
fn launcher_is_a_chord_or_an_exec() {
    assert_eq!(run("\"launcher\""), ["Ctrl-Shift-SPACE"]);
    assert_eq!(
        run_with("\"launcher\"", "launcher = \"Super-Space\"\n"),
        ["Super-SPACE"]
    );
    assert_eq!(
        run_with(
            "\"launcher\"",
            "launcher = { exec = [\"rofi\", \"-show\", \"drun\"] }\n"
        ),
        [r#"exec(["rofi", "-show", "drun"])"#]
    );
}

#[test]
fn exec_notify_and_builtins_are_effects() {
    assert_eq!(
        run("{ exec = [\"gnome-terminal\", \"--\", \"top\"] }"),
        [r#"exec(["gnome-terminal", "--", "top"])"#]
    );
    assert_eq!(run("{ notify = \"Hello\" }"), [r#"notify("Hello")"#]);
    assert_eq!(
        run("{ builtin = \"log_context\" }"),
        ["builtin(log_context)"]
    );
    assert_eq!(
        run("{ builtin = \"diagnostics\" }"),
        ["builtin(diagnostics)"]
    );
}

#[test]
fn effects_are_recorded_in_order_with_keys() {
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap(
            "t",
            "{}",
            "\"Cmd-A\" = [\"F1\", { notify = \"x\" }, \"F2\"]",
        ),
    )]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .tap("A")
        .up(KBD, "LEFTMETA");
    let events = rig.take_events();
    let shape: Vec<String> = events
        .iter()
        .map(|e| match e {
            OutEvent::Key { key, source, .. } => {
                assert_eq!(*source, Source::Synthetic);
                key.to_string()
            }
            OutEvent::Effect(Effect::Notify(s)) => format!("notify {s}"),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(shape, ["F1", "F1", "notify x", "F2", "F2"]);
}

#[test]
fn type_context_types_the_report() {
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Cmd-A\" = { builtin = \"type_context\" }"),
    )]);
    let mut rig = Rig::new(&cfg);
    rig.focus("xy")
        .down(KBD, "LEFTMETA")
        .tap("A")
        .up(KBD, "LEFTMETA");
    let typed: String = rig
        .take()
        .iter()
        .map(|t| match t.as_str() {
            "ENTER" => '\n',
            "SPACE" => ' ',
            "SEMICOLON" => ';',
            "Shift-SEMICOLON" => ':',
            "Shift-MINUS" => '_',
            t => t.chars().last().unwrap().to_ascii_lowercase(),
        })
        .collect();
    assert!(typed.starts_with("class: xy\napp_id: xy\n"), "{typed}");
    assert!(typed.contains("kbtype: apple\n"), "{typed}");
    assert!(typed.contains("keymaps: t\n"), "{typed}");
    assert!(Builtin::TypeContext.name() == "type_context");
}
