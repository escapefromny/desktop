//! A chord in cabbie's notation ("Shift-Cmd-Z", "Ctrl-W", "Cmd-Comma"),
//! as the menu shows it with Mac glyphs ("⇧⌘Z", "⌃W", "⌘,").
//!
//! The notation is cabbie's input side (keys.md, Roles): modifier roles
//! and a key name joined by `-`, the key last, the modifiers in any order,
//! each role named at most once, names ignoring ASCII case. Roles are
//! `Cmd`, `Option`, `Ctrl`, `Shift` and `Fn`, the first four also as
//! `L…`/`R…` forms, which show the same glyph. Key names are the kernel's
//! `KEY_*` names without the prefix, as cabbie prints them (`W`, `COMMA`,
//! `DOT`, `ESC`, `PAGEUP`), and the friendlier names keys.md writes
//! (`Comma`, `Period`, `Escape`, `PageUp`).
//!
//! Shown as: `fn` when Fn is held, then ⌃ ⌥ ⇧ ⌘ (Mac order), then the key.
//! A chord that does not parse (unknown or repeated role, raw modifier
//! tokens, an empty part, a role where the key goes, a key name with other
//! than letters, digits and `_`) has no display, so the raw accelerator is
//! shown. The extension's `chord-glyphs.ts` follows the same rules.

/// The glyph of each role, in the order they are shown. `Fn` comes first,
/// as the Mac keyboard's own fn legend.
const ORDER: [(Role, &str); 5] = [
    (Role::Fn, "fn"),
    (Role::Ctrl, "⌃"),
    (Role::Option, "⌥"),
    (Role::Shift, "⇧"),
    (Role::Cmd, "⌘"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Fn,
    Ctrl,
    Option,
    Shift,
    Cmd,
}

/// The role a modifier name names, its L/R forms included.
fn role(name: &str) -> Option<Role> {
    let lower = name.to_ascii_lowercase();
    if lower == "fn" {
        return Some(Role::Fn);
    }
    let base = lower
        .strip_prefix('l')
        .or_else(|| lower.strip_prefix('r'))
        .filter(|b| is_sided(b));
    match base.unwrap_or(&lower) {
        "cmd" => Some(Role::Cmd),
        "option" => Some(Role::Option),
        "ctrl" => Some(Role::Ctrl),
        "shift" => Some(Role::Shift),
        _ => None,
    }
}

fn is_sided(base: &str) -> bool {
    matches!(base, "cmd" | "option" | "ctrl" | "shift")
}

/// How a key name is shown: the Mac symbol where there is one, letters
/// upper-case, digits and punctuation as the character, other names as
/// cabbie wrote them.
fn key(name: &str) -> String {
    let upper = name.to_ascii_uppercase();
    let shown = match upper.as_str() {
        "MINUS" => "-",
        "EQUAL" => "=",
        "LEFTBRACE" => "[",
        "RIGHTBRACE" => "]",
        "SEMICOLON" => ";",
        "APOSTROPHE" => "'",
        "GRAVE" => "`",
        "BACKSLASH" => "\\",
        "COMMA" => ",",
        "DOT" | "PERIOD" => ".",
        "SLASH" => "/",
        "ENTER" | "RETURN" => "↩",
        "KPENTER" => "⌤",
        "BACKSPACE" => "⌫",
        "DELETE" => "⌦",
        "TAB" => "⇥",
        "ESC" | "ESCAPE" => "⎋",
        "SPACE" => "Space",
        "LEFT" => "←",
        "RIGHT" => "→",
        "UP" => "↑",
        "DOWN" => "↓",
        "HOME" => "↖",
        "END" => "↘",
        "PAGEUP" => "⇞",
        "PAGEDOWN" => "⇟",
        "CAPSLOCK" => "⇪",
        _ if function_key(&upper) => return upper,
        _ if upper.len() == 1 && upper.as_bytes()[0].is_ascii_alphanumeric() => return upper,
        _ => return name.to_string(),
    };
    shown.to_string()
}

/// F1 to F24.
fn function_key(upper: &str) -> bool {
    upper
        .strip_prefix('F')
        .filter(|n| !n.starts_with('0'))
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n))
}

/// `chord` with Mac glyphs, or None when it does not parse.
pub(crate) fn display(chord: &str) -> Option<String> {
    let parts: Vec<&str> = chord.split('-').collect();
    let (last, mods) = parts.split_last()?;
    // Key names are letters, digits and `_` (`KP1`, `ROTATE_DISPLAY`).
    if last.is_empty() || !last.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    // A role where the key goes ("Cmd", "Shift-Cmd") is not a chord.
    if role(last).is_some() {
        return None;
    }
    let mut held: Vec<Role> = Vec::new();
    for name in mods {
        let r = role(name)?;
        if held.contains(&r) {
            return None;
        }
        held.push(r);
    }
    let mut out: String = ORDER
        .iter()
        .filter(|(r, _)| held.contains(r))
        .map(|(_, g)| *g)
        .collect();
    out.push_str(&key(last));
    Some(out)
}

#[cfg(test)]
#[path = "glyphs_tests.rs"]
mod tests;
