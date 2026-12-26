//! Where action errors point, and which forms fit where.

mod common;

use common::*;

const STATES: &str = "[state.flag]\ndefault = true\n[state.dk]\ndefault = \"\"\n";

const KEYMAP: &str = r#"[[keymap]]
name = "t"
[keymap.map]
B = []
C = { sleep_ms = 5 }
D = ["A", "ignore"]
E = [{ bind = "Alt-Tab" }, "A"]
F = [{ multitap = ["A", "B"] }]
G = { latch = "flag", on = { multitap = ["A", "B"] }, off = "A", then = "keep" }
H = "$dk"
I = { text = "café" }
J = { unicode = "a\u0007" }
K = { text = "" }
L = { bind = "A" }
M = { multitap = ["A"] }
N = { exec = [] }
O = { builtin = "nope" }
P = { text = "x", unicode = "y" }
Q = { frob = 1 }
R = { set = "nope", value = 1 }
S = { set = "flag" }
T = { set = "flag", value = "x" }
U = { set = "dk", value = "$flag" }
V = { latch = "dk", on = "A", off = "B", then = "keep" }
W = { latch = "flag", on = "A" }
X = { latch = "flag", on = "A", off = "B", then = "never" }
Y = ["A", { sleep_ms = 2001 }]
Z = 5
"Cmd-Bogus" = "A"
"Cmd-Q" = "Ctrl-Nope"
F1 = { set = "dk", value = "$nope" }
F2 = { text = "$flag" }
F3 = { exec = ["", "x"] }
F4 = { builtin = "diagnostics", text = "x" }
F5 = { set = "flag", value = true, then = "keep" }
"#;

#[test]
fn every_action_error_is_located() {
    let found = errors(&[("settings.toml", STATES), ("keymaps/t.toml", KEYMAP)]);
    let expected = [
        r#"keymaps/t.toml:4:5: an empty sequence does nothing; write "ignore" to swallow a combo"#,
        r#"keymaps/t.toml:5:5: `sleep_ms` only works inside a sequence"#,
        r#"keymaps/t.toml:6:11: "ignore" cannot be part of a sequence"#,
        r#"keymaps/t.toml:7:28: only `set` can follow a `bind` in a sequence: the bind keeps its modifiers down until the role is released, so it goes last"#,
        r#"keymaps/t.toml:8:6: `multitap` only works as a whole keymap entry"#,
        r#"keymaps/t.toml:9:28: `multitap` only works as a whole keymap entry"#,
        r#"keymaps/t.toml:10:5: `$dk` reads a state variable, which only works as the value of text, unicode or set"#,
        r#"keymaps/t.toml:11:18: `text` types US-layout keys, and 'é' has none; use `unicode`"#,
        r#"keymaps/t.toml:12:17: `unicode` cannot type the control character '\u{7}'"#,
        r#"keymaps/t.toml:13:14: `text` needs something to type"#,
        r#"keymaps/t.toml:14:14: `bind` holds output modifiers, and `A` has none"#,
        r#"keymaps/t.toml:15:18: `multitap` needs an action for at least one and two taps"#,
        r#"keymaps/t.toml:16:14: `exec` needs at least the program to run"#,
        r#"keymaps/t.toml:17:17: unknown builtin `nope`; expected one of: toggle_enabled, toggle_forced_numpad, toggle_capslock_notify, toggle_numlock_notify, diagnostics, type_context, log_context"#,
        r#"keymaps/t.toml:18:5: an action table has one action, not text and unicode"#,
        r#"keymaps/t.toml:19:5: an action table needs one of: bind, sleep_ms, text, unicode, set, latch, multitap, exec, builtin, notify"#,
        r#"keymaps/t.toml:19:7: unknown key `frob` in an action table; expected bind, sleep_ms, text, unicode, set, latch, multitap, exec, builtin, notify"#,
        r#"keymaps/t.toml:20:13: unknown state variable `nope`; declare it in settings.toml as [state.nope]"#,
        r#"keymaps/t.toml:21:5: `set` needs a `value` for `flag`"#,
        r#"keymaps/t.toml:22:29: expected a boolean for `flag`, found a string"#,
        r#"keymaps/t.toml:23:27: `set = "dk"` needs a string, and `flag` is a boolean"#,
        r#"keymaps/t.toml:24:15: `latch` needs a boolean, and `dk` is a string"#,
        r#"keymaps/t.toml:25:5: `latch` needs `off`"#,
        r#"keymaps/t.toml:25:5: `latch` needs `then` ("toggle" or "keep")"#,
        r#"keymaps/t.toml:26:51: unknown `then` `never`; expected toggle, keep"#,
        r#"keymaps/t.toml:27:24: `sleep_ms` must be from 0 to 2000"#,
        r#"keymaps/t.toml:28:5: expected an action (a chord or keyword string, a sequence or an action table), found an integer"#,
        r#"keymaps/t.toml:29:6: unknown key `Bogus`"#,
        r#"keymaps/t.toml:30:17: unknown key `Nope`"#,
        r#"keymaps/t.toml:31:28: unknown state variable `nope`; declare it in settings.toml as [state.nope]"#,
        r#"keymaps/t.toml:32:15: `text` needs a string, and `flag` is a boolean"#,
        r#"keymaps/t.toml:33:16: the program to `exec` is empty"#,
        r#"keymaps/t.toml:34:6: an action table has one action, not text and builtin"#,
        r#"keymaps/t.toml:35:36: unknown key `then` in a `set` action; expected set, value"#,
    ];
    assert_eq!(found, expected);
}

#[test]
fn exec_arguments_cannot_hold_nul() {
    assert_error(
        &[(
            "keymaps/t.toml",
            "[[keymap]]\nname = \"t\"\n[keymap.map]\nA = { exec = [\"sh\", \"a\\u0000b\"] }\n",
        )],
        "keymaps/t.toml:4:21: `exec` arguments cannot contain NUL",
    );
}
