//! Which accelerators to ask cabbie about, in the syntax it takes, and
//! putting its answers on the items.
//!
//! An item's `accel` is a GTK accelerator ("<Primary>w", "F11") or, from a
//! dbusmenu app, the display form "Ctrl+Shift+Z". cabbie takes GTK
//! syntax, so the display form is converted; GTK strings are sent as they
//! are (keysym names keep GTK's case). An accelerator snake cannot parse
//! (`frame::keys::normalize_accel`) is not sent.

use crate::frame::keys::normalize_accel;
use crate::frame::{Frame, PREFIX};
use crate::menu::avail::Exported;
use crate::model::MenuItem;

use super::glyphs;

/// `accel` in GTK accelerator syntax, or None when it does not parse.
pub(crate) fn to_gtk(accel: &str) -> Option<String> {
    let accel = accel.trim();
    normalize_accel(accel)?;
    if accel.starts_with('<') || !accel.contains('+') {
        return Some(accel.to_string());
    }
    let parts: Vec<&str> = accel.split('+').collect();
    let (key, mods) = parts.split_last()?;
    let mut out = String::new();
    for m in mods {
        out.push_str(modifier(m)?);
    }
    out.push_str(&keysym(key)?);
    Some(out)
}

/// The GTK modifier of a display-form modifier name.
fn modifier(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" | "primary" => Some("<Control>"),
        "shift" => Some("<Shift>"),
        "alt" | "mod1" => Some("<Alt>"),
        "super" => Some("<Super>"),
        "meta" => Some("<Meta>"),
        _ => None,
    }
}

/// The GTK keysym name of a display-form key: a letter in lower case (as
/// GTK writes accelerators), punctuation by its keysym name, a named key
/// as it is (dbusmenu already gives keysym names).
fn keysym(key: &str) -> Option<String> {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return Some(match key {
            "Enter" => "Return".to_string(),
            "Space" => "space".to_string(),
            other => other.to_string(),
        });
    };
    if c.is_ascii_alphanumeric() {
        return Some(c.to_ascii_lowercase().to_string());
    }
    let name = match c {
        ',' => "comma",
        '.' => "period",
        '/' => "slash",
        '-' => "minus",
        '=' => "equal",
        '+' => "plus",
        '?' => "question",
        ';' => "semicolon",
        ':' => "colon",
        '\'' => "apostrophe",
        '"' => "quotedbl",
        '`' => "grave",
        '~' => "asciitilde",
        '[' => "bracketleft",
        ']' => "bracketright",
        '{' => "braceleft",
        '}' => "braceright",
        '\\' => "backslash",
        '|' => "bar",
        '!' => "exclam",
        '@' => "at",
        '#' => "numbersign",
        '$' => "dollar",
        '%' => "percent",
        '^' => "asciicircum",
        '&' => "ampersand",
        '*' => "asterisk",
        '(' => "parenleft",
        ')' => "parenright",
        '_' => "underscore",
        '<' => "less",
        '>' => "greater",
        _ => return None,
    };
    Some(name.to_string())
}

/// Every `accel` in `items`, children included, once each, in order.
pub(crate) fn accels(items: &[MenuItem]) -> Vec<String> {
    let mut out = Vec::new();
    collect(items, &mut out);
    out
}

fn collect(items: &[MenuItem], out: &mut Vec<String>) {
    for item in items {
        if !item.accel.is_empty() && !out.contains(&item.accel) {
            out.push(item.accel.clone());
        }
        collect(&item.children, out);
    }
}

/// Every accelerator the frame's menus show, as an open with no live
/// state renders them: what a prefetch asks for.
pub(crate) fn frame_accels(frame: &Frame) -> Vec<String> {
    let mut out = Vec::new();
    for key in frame.keys() {
        if let Some(items) = frame.render(&format!("{PREFIX}{key}"), &Exported) {
            collect(&items, &mut out);
        }
    }
    out
}

/// Sets `accel_display` on every item in `items` (children included)
/// whose accelerator `chord` maps to a chord that parses; clears it on the
/// others, so only a non-empty cabbie chord ever sets it.
pub(crate) fn decorate(items: &mut [MenuItem], chord: &dyn Fn(&str) -> Option<String>) {
    for item in items {
        item.accel_display = match item.accel.as_str() {
            "" => String::new(),
            accel => chord(accel)
                .and_then(|c| glyphs::display(&c))
                .unwrap_or_default(),
        };
        decorate(&mut item.children, chord);
    }
}

#[cfg(test)]
#[path = "accel_tests.rs"]
mod tests;
