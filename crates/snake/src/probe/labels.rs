//! From the key a shortcuts dialog shows to the GTK accelerator.
//!
//! The dialog names each accelerator the way `gtk_accelerator_get_label`
//! prints it in the C locale: modifiers `Shift+`, `Ctrl+`, `Alt+`,
//! `Super+` (`<Primary>` prints as `Ctrl`), then the key: a character the
//! key types, uppercased (`Z`, `,`, `?`, `+`), `Space` and `Backslash`, or
//! else the keysym's name with `_` printed as a space (`Page Up`, `F10`,
//! `Return`). Alternatives are separated by spaces (`Return Ctrl+O`).
//! Reading it back: a character goes to its keysym (`,` → `comma`), a
//! name to the keysym with the spaces back to `_` (`Page Up` →
//! `Page_Up`). Keypad keys print like the main keys (`KP_Add` as `+`), so
//! they read back as the main key.

use crate::layout::accel::canonical;

/// Each modifier as the dialog prints it, and the accelerator's; None for
/// one a table cannot hold (format 1 rejects Meta and Hyper).
const MODIFIERS: &[(&str, Option<&str>)] = &[
    ("Shift", Some("<Shift>")),
    ("Ctrl", Some("<Primary>")),
    ("Alt", Some("<Alt>")),
    ("Super", Some("<Super>")),
    ("Hyper", None),
    ("Meta", None),
];

/// The keysym of each printable ASCII character but letters and digits.
const PUNCTUATION: &[(char, &str)] = &[
    ('!', "exclam"),
    ('"', "quotedbl"),
    ('#', "numbersign"),
    ('$', "dollar"),
    ('%', "percent"),
    ('&', "ampersand"),
    ('\'', "apostrophe"),
    ('(', "parenleft"),
    (')', "parenright"),
    ('*', "asterisk"),
    ('+', "plus"),
    (',', "comma"),
    ('-', "minus"),
    ('.', "period"),
    ('/', "slash"),
    (':', "colon"),
    (';', "semicolon"),
    ('<', "less"),
    ('=', "equal"),
    ('>', "greater"),
    ('?', "question"),
    ('@', "at"),
    ('[', "bracketleft"),
    ('\\', "backslash"),
    (']', "bracketright"),
    ('^', "asciicircum"),
    ('_', "underscore"),
    ('`', "grave"),
    ('{', "braceleft"),
    ('|', "bar"),
    ('}', "braceright"),
    ('~', "asciitilde"),
];

/// The keysym of the key part of a label.
fn keysym(key: &str) -> Result<String, String> {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (None, _) => Err("no key".into()),
        (Some(c), None) if c.is_ascii_alphanumeric() => Ok(c.to_ascii_lowercase().to_string()),
        (Some(c), None) => PUNCTUATION
            .iter()
            .find(|(p, _)| *p == c)
            .map(|(_, name)| name.to_string())
            .ok_or_else(|| format!("{c:?} is not a key this reads back")),
        _ if key == "Space" => Ok("space".into()),
        _ if key == "Backslash" => Ok("backslash".into()),
        _ => {
            let name = key.replace(' ', "_");
            let ok = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !name.starts_with('_')
                && !name.ends_with('_')
                && !name.contains("__");
            if ok {
                Ok(name)
            } else {
                Err(format!("{key:?} is not a key name"))
            }
        }
    }
}

/// One accelerator as the dialog prints it (`Shift+Ctrl+Page Up`), as
/// `canonical` writes it (`<Primary><Shift>Page_Up`).
pub(crate) fn accel(label: &str) -> Result<String, String> {
    let mut rest = label;
    let mut mods = String::new();
    'strip: loop {
        for (name, accel) in MODIFIERS {
            let Some(after) = rest.strip_prefix(name).and_then(|r| r.strip_prefix('+')) else {
                continue;
            };
            match accel {
                Some(a) => mods.push_str(a),
                None => return Err(format!("{label:?}: {name} is not a modifier a table holds")),
            }
            rest = after;
            continue 'strip;
        }
        break;
    }
    let key = keysym(rest).map_err(|e| format!("{label:?}: {e}"))?;
    canonical(&format!("{mods}{key}")).ok_or_else(|| format!("{label:?} is not a GTK accelerator"))
}

/// The first of the `count` alternatives the dialog prints in `label`.
/// None when it shows no key (`count` 0). An alternative's key may hold
/// spaces (`Page Up`), so the label is split into exactly `count`
/// alternatives that each read back; if no split does, or two splits
/// disagree on the first, the label is not read (never guessed).
pub(crate) fn first(label: &str, count: usize) -> Result<Option<String>, String> {
    if count == 0 {
        return Ok(None);
    }
    let words: Vec<&str> = label.split(' ').collect();
    if words.iter().any(|w| w.is_empty()) {
        return Err(format!("{label:?}: unexpected spacing"));
    }
    let mut firsts: Vec<String> = Vec::new();
    splits(&words, count, &mut |alternatives| {
        if let Some(f) = alternatives.first() {
            if !firsts.contains(f) {
                firsts.push(f.clone());
            }
        }
    });
    match firsts.as_slice() {
        [one] => Ok(Some(one.clone())),
        [] => Err(format!("{label:?} does not read as {count} accelerator(s)")),
        many => Err(format!("{label:?} reads several ways: {}", many.join(", "))),
    }
}

/// Calls `found` with every way to cut `words` into `count` runs that each
/// read back as an accelerator.
fn splits(words: &[&str], count: usize, found: &mut dyn FnMut(&[String])) {
    fn go(words: &[&str], count: usize, acc: &mut Vec<String>, found: &mut dyn FnMut(&[String])) {
        if count == 0 {
            if words.is_empty() {
                found(acc);
            }
            return;
        }
        // Leave at least one word for each later alternative.
        for end in 1..=words.len().saturating_sub(count - 1) {
            if let Ok(a) = accel(&words[..end].join(" ")) {
                acc.push(a);
                go(&words[end..], count - 1, acc, found);
                acc.pop();
            }
        }
    }
    go(words, count, &mut Vec::new(), found);
}
