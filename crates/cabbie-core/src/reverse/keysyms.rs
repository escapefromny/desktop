//! The keysym names GTK accelerators use, and the evdev key and shift
//! level that type each one on the US layout.
//!
//! Sources, all on a stock Ubuntu install:
//!
//! - Names and their aliases: GDK's keysym table (`gdk_keyval_from_name`
//!   in GTK 4.22, checked through `Gtk.accelerator_parse`), which takes
//!   them from X11's keysymdef. The ASCII keysyms' values are their
//!   character codes, so they are typed with [`us_keystroke`]. Names are
//!   case-sensitive (`Return`, not `return`); GDK accepts the `XF86`
//!   names with or without that prefix (`XF86AudioPlay`, `AudioPlay`).
//! - Which key types each: xkeyboard-config's `symbols/us` (basic),
//!   `symbols/pc`, `symbols/keypad` and `symbols/inet` (evdev), with the
//!   xkb names matched to evdev codes by `keycodes/evdev`
//!   (`/usr/share/X11/xkb`).
//!
//! `Print` is on two keys: KEY_SYSRQ (`<PRSC>`, the key labelled Print
//! Screen) and KEY_PRINT (`<I218>` in `symbols/inet`), which is what a
//! config's `Print` names and what the defaults emit for screenshots. The
//! table places it on KEY_SYSRQ, and [`typed_as`] counts an output on
//! KEY_PRINT as that key.
//!
//! Deliberately left out: F13 and above (xkb's evdev map types `XF86Tools`,
//! `XF86Launch5`, … on those keys, not `F13`); the keypad's NumLock-off
//! level (`KP_Home`, …); other keysyms on more than one key (`Redo`,
//! `Cancel`); modifier and lock keysyms; and anything the US layout cannot type
//! without a dead key or compose (`eacute`, `ssharp`). Those accelerators
//! name a key cabbie cannot produce.

use cabbie_config::{Key, us_keystroke};

/// ASCII keysyms by name, with the character each one is.
const ASCII: &[(&str, char)] = &[
    ("space", ' '),
    ("exclam", '!'),
    ("quotedbl", '"'),
    ("numbersign", '#'),
    ("dollar", '$'),
    ("percent", '%'),
    ("ampersand", '&'),
    ("apostrophe", '\''),
    ("quoteright", '\''),
    ("parenleft", '('),
    ("parenright", ')'),
    ("asterisk", '*'),
    ("plus", '+'),
    ("comma", ','),
    ("minus", '-'),
    ("period", '.'),
    ("slash", '/'),
    ("colon", ':'),
    ("semicolon", ';'),
    ("less", '<'),
    ("equal", '='),
    ("greater", '>'),
    ("question", '?'),
    ("at", '@'),
    ("bracketleft", '['),
    ("backslash", '\\'),
    ("bracketright", ']'),
    ("asciicircum", '^'),
    ("underscore", '_'),
    ("grave", '`'),
    ("quoteleft", '`'),
    ("braceleft", '{'),
    ("bar", '|'),
    ("braceright", '}'),
    ("asciitilde", '~'),
];

/// Every other keysym by name, with its evdev key and whether it is on the
/// shifted level.
const NAMED: &[(&str, &str, bool)] = &[
    ("Return", "ENTER", false),
    ("Tab", "TAB", false),
    ("ISO_Left_Tab", "TAB", true),
    ("BackSpace", "BACKSPACE", false),
    ("Escape", "ESC", false),
    ("Delete", "DELETE", false),
    ("Insert", "INSERT", false),
    ("Home", "HOME", false),
    ("End", "END", false),
    ("Page_Up", "PAGEUP", false),
    ("Prior", "PAGEUP", false),
    ("Page_Down", "PAGEDOWN", false),
    ("Next", "PAGEDOWN", false),
    ("Left", "LEFT", false),
    ("Right", "RIGHT", false),
    ("Up", "UP", false),
    ("Down", "DOWN", false),
    ("Menu", "COMPOSE", false),
    ("Print", "SYSRQ", false),
    ("Pause", "PAUSE", false),
    ("Scroll_Lock", "SCROLLLOCK", false),
    ("F1", "F1", false),
    ("F2", "F2", false),
    ("F3", "F3", false),
    ("F4", "F4", false),
    ("F5", "F5", false),
    ("F6", "F6", false),
    ("F7", "F7", false),
    ("F8", "F8", false),
    ("F9", "F9", false),
    ("F10", "F10", false),
    ("F11", "F11", false),
    ("F12", "F12", false),
    ("KP_0", "KP0", false),
    ("KP_1", "KP1", false),
    ("KP_2", "KP2", false),
    ("KP_3", "KP3", false),
    ("KP_4", "KP4", false),
    ("KP_5", "KP5", false),
    ("KP_6", "KP6", false),
    ("KP_7", "KP7", false),
    ("KP_8", "KP8", false),
    ("KP_9", "KP9", false),
    ("KP_Decimal", "KPDOT", false),
    ("KP_Add", "KPPLUS", false),
    ("KP_Subtract", "KPMINUS", false),
    ("KP_Multiply", "KPASTERISK", false),
    ("KP_Divide", "KPSLASH", false),
    ("KP_Enter", "KPENTER", false),
    ("KP_Equal", "KPEQUAL", false),
    ("Undo", "UNDO", false),
    ("Find", "FIND", false),
    ("Help", "HELP", false),
];

/// The `XF86…` keysyms, by name without the prefix.
const XF86: &[(&str, &str)] = &[
    ("AudioPlay", "PLAYPAUSE"),
    ("AudioNext", "NEXTSONG"),
    ("AudioPrev", "PREVIOUSSONG"),
    ("AudioStop", "STOPCD"),
    ("AudioMute", "MUTE"),
    ("AudioRaiseVolume", "VOLUMEUP"),
    ("AudioLowerVolume", "VOLUMEDOWN"),
    ("Back", "BACK"),
    ("Forward", "FORWARD"),
    ("Reload", "REFRESH"),
    ("HomePage", "HOMEPAGE"),
    ("Search", "SEARCH"),
    ("Mail", "MAIL"),
    ("Calculator", "CALC"),
    ("Copy", "COPY"),
    ("Cut", "CUT"),
    ("Paste", "PASTE"),
];

/// Where a keysym is on the US layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Place {
    pub key: Key,
    /// The keysym is on the shifted level, so typing it holds Shift.
    pub shift: bool,
}

fn key(name: &str) -> Key {
    Key::from_name(name).expect("keysym table keys are kernel key names")
}

/// Where keysym `name` is, if the US layout types it. A single upper-case
/// letter names its lower-case keysym, as GTK lowers an accelerator's
/// keyval: `W` is `w`, with no Shift.
pub(crate) fn place(name: &str) -> Option<Place> {
    let mut chars = name.chars();
    let single = match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
        _ => None,
    };
    let c = single.or_else(|| ASCII.iter().find(|(n, _)| *n == name).map(|&(_, c)| c));
    if let Some(c) = c {
        let stroke = us_keystroke(c)?;
        return Some(Place {
            key: stroke.key,
            shift: stroke.shift,
        });
    }
    if let Some(&(_, k, shift)) = NAMED.iter().find(|(n, _, _)| *n == name) {
        return Some(Place { key: key(k), shift });
    }
    let bare = name.strip_prefix("XF86").unwrap_or(name);
    XF86.iter().find(|(n, _)| *n == bare).map(|&(_, k)| Place {
        key: key(k),
        shift: false,
    })
}

/// Keys that type the same keysym as a key of the table on their base
/// level, with that key.
const SAME_KEYSYM: &[(&str, &str)] = &[("PRINT", "SYSRQ")];

/// The key of the table that types what `key` types: `key` itself unless
/// it is in [`SAME_KEYSYM`].
pub(crate) fn typed_as(key: Key) -> Key {
    SAME_KEYSYM
        .iter()
        .find(|(k, _)| Key::from_name(k) == Some(key))
        .map_or(key, |&(_, table)| self::key(table))
}

/// Every keysym name the table knows, for tests.
#[cfg(test)]
pub(crate) fn names() -> Vec<String> {
    let letters = ('a'..='z').chain('A'..='Z').chain('0'..='9');
    letters
        .map(String::from)
        .chain(ASCII.iter().map(|(n, _)| (*n).to_owned()))
        .chain(NAMED.iter().map(|(n, _, _)| (*n).to_owned()))
        .chain(
            XF86.iter()
                .flat_map(|(n, _)| [(*n).to_owned(), format!("XF86{n}")]),
        )
        .collect()
}
