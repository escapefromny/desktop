//! Keystroke capture and conversion to GNOME accelerator strings.

mod format;

pub use format::{format_accelerator, format_binding};

/// Normalized modifier flags for shortcut capture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
}

impl Modifiers {
    /// Returns `true` when no modifier keys are held.
    pub fn is_empty(self) -> bool {
        !(self.control || self.alt || self.shift || self.super_key)
    }

    /// Returns `true` when at least one primary shortcut modifier (`Ctrl`, `Alt`, or `Super`) is held.
    pub fn has_primary(self) -> bool {
        self.control || self.alt || self.super_key
    }
}

/// Outcome of inspecting a single key press while recording a shortcut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureResult {
    /// Bare Escape pressed — cancel recording without changing the binding.
    Cancel,
    /// Bare modifier key or unsafe/unsupported key — ignore and stay in recording mode.
    Ignore,
    /// Valid GNOME accelerator string ready to store in GSettings.
    Captured(String),
}

/// Converts a GPUI [`gpui::Keystroke`] into a [`CaptureResult`].
pub fn capture_gpui_keystroke(keystroke: &gpui::Keystroke) -> CaptureResult {
    let mods = Modifiers {
        control: keystroke.modifiers.control,
        alt: keystroke.modifiers.alt,
        shift: keystroke.modifiers.shift,
        super_key: keystroke.modifiers.platform,
    };
    capture_key(&keystroke.key, mods)
}

/// Pure key-capture converter mapping GPUI key name + modifiers to a GNOME accelerator.
///
/// To prevent globally hijacking normal typing in GNOME Shell, all keys other than
/// `F1`–`F24` and `XF86*` require at least one primary modifier (`Ctrl`, `Alt`, or `Super`).
pub fn capture_key(key: &str, mods: Modifiers) -> CaptureResult {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return CaptureResult::Ignore;
    }
    let lower = trimmed.to_ascii_lowercase();
    if is_bare_modifier(&lower) {
        return CaptureResult::Ignore;
    }
    if lower == "escape" && mods.is_empty() {
        return CaptureResult::Cancel;
    }

    let Some((keysym, allow_unmodified)) = to_gnome_keysym(trimmed, &lower) else {
        return CaptureResult::Ignore;
    };
    if !allow_unmodified && !mods.has_primary() {
        return CaptureResult::Ignore;
    }

    let mut accel = String::new();
    if mods.control {
        accel.push_str("<Control>");
    }
    if mods.shift {
        accel.push_str("<Shift>");
    }
    if mods.alt {
        accel.push_str("<Alt>");
    }
    if mods.super_key {
        accel.push_str("<Super>");
    }
    accel.push_str(&keysym);
    CaptureResult::Captured(accel)
}

const BARE_MODIFIERS: &[&str] = &[
    "shift",
    "shift_l",
    "shift_r",
    "control",
    "ctrl",
    "control_l",
    "control_r",
    "alt",
    "alt_l",
    "alt_r",
    "option",
    "super",
    "super_l",
    "super_r",
    "meta",
    "meta_l",
    "meta_r",
    "command",
    "cmd",
    "win",
    "platform",
    "function",
    "fn",
    "capslock",
    "caps_lock",
    "numlock",
    "num_lock",
    "iso_level3_shift",
];

fn is_bare_modifier(lower: &str) -> bool {
    BARE_MODIFIERS.contains(&lower)
}

/// Returns `(gnome_keysym, allow_without_primary_modifier)`.
fn to_gnome_keysym(raw: &str, lower: &str) -> Option<(String, bool)> {
    if lower.starts_with("xf86") {
        return Some((normalize_xf86(raw), true));
    }
    if let Some(num) = lower.strip_prefix('f')
        && !num.is_empty()
        && num.chars().all(|c| c.is_ascii_digit())
        && let Ok(n) = num.parse::<u8>()
        && (1..=24).contains(&n)
    {
        return Some((format!("F{n}"), true));
    }

    let mapped = match lower {
        "escape" => "Escape",
        "enter" | "return" => "Return",
        "tab" => "Tab",
        "backspace" => "BackSpace",
        "delete" => "Delete",
        "insert" => "Insert",
        "space" | " " => "space",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        "home" => "Home",
        "end" => "End",
        "pageup" | "page_up" => "Page_Up",
        "pagedown" | "page_down" => "Page_Down",
        "-" | "minus" => "minus",
        "=" | "equal" => "equal",
        "+" | "plus" => "plus",
        "_" | "underscore" => "underscore",
        "[" | "bracketleft" => "bracketleft",
        "]" | "bracketright" => "bracketright",
        "{" | "braceleft" => "braceleft",
        "}" | "braceright" => "braceright",
        ";" | "semicolon" => "semicolon",
        ":" | "colon" => "colon",
        "'" | "apostrophe" => "apostrophe",
        "\"" | "quotedbl" => "quotedbl",
        "," | "comma" => "comma",
        "<" | "less" => "less",
        "." | "period" => "period",
        ">" | "greater" => "greater",
        "/" | "slash" => "slash",
        "?" | "question" => "question",
        "\\" | "backslash" => "backslash",
        "|" | "bar" => "bar",
        "`" | "grave" => "grave",
        "~" | "asciitilde" => "asciitilde",
        "!" | "exclam" => "exclam",
        "@" | "at" => "at",
        "#" | "numbersign" => "numbersign",
        "$" | "dollar" => "dollar",
        "%" | "percent" => "percent",
        "^" | "asciicircum" => "asciicircum",
        "&" | "ampersand" => "ampersand",
        "*" | "asterisk" => "asterisk",
        "(" | "parenleft" => "parenleft",
        ")" | "parenright" => "parenright",
        _ => {
            if lower.len() == 1 {
                let ch = lower.chars().next()?;
                if ch.is_ascii_alphanumeric() {
                    return Some((ch.to_string(), false));
                }
            }
            return None;
        }
    };
    Some((mapped.to_owned(), false))
}

fn normalize_xf86(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "xf86launcha" => "XF86LaunchA".to_owned(),
        "xf86launchb" => "XF86LaunchB".to_owned(),
        _ if raw.starts_with("XF86") => raw.to_owned(),
        _ => format!("XF86{}", &raw[4..]),
    }
}

#[cfg(test)]
mod tests;
