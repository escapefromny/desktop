use std::collections::HashMap;
use zbus::zvariant;

// ---------------------------------------------------------------------------
// Dbusmenu fetching
// ---------------------------------------------------------------------------

/// Convert a dbusmenu shortcut property (aas) to a display string like "Ctrl+C".
pub(crate) fn parse_dbusmenu_shortcut(props: &HashMap<String, zvariant::OwnedValue>) -> String {
    let shortcut_val = match props.get("shortcut") {
        Some(v) => v,
        None => return String::new(),
    };

    // shortcut is aas — array of arrays of strings, e.g. [["Control", "c"]]
    // We take the first combo.
    let combos: Vec<Vec<String>> = match <Vec<Vec<String>>>::try_from(shortcut_val.clone()) {
        Ok(v) => v,
        Err(_) => return String::new(),
    };

    let combo = match combos.first() {
        Some(c) => c,
        None => return String::new(),
    };

    if combo.is_empty() {
        return String::new();
    }

    // Last element is the key, everything before is modifiers
    let mods = &combo[..combo.len() - 1];
    let key = &combo[combo.len() - 1];

    let mut parts = Vec::new();
    for m in mods {
        match m.as_str() {
            "Control" => parts.push("Ctrl"),
            "Alt" => parts.push("Alt"),
            "Shift" => parts.push("Shift"),
            "Super" => parts.push("Super"),
            other => parts.push(other),
        }
    }
    parts.push(key_name(key));
    parts.join("+")
}

/// The keysym name of `key`. Chrome gives some keys on Wayland as the
/// character they type instead.
fn key_name(key: &str) -> &str {
    match key {
        "\u{8}" => "BackSpace",
        "\t" => "Tab",
        "\r" => "Return",
        "\u{1b}" => "Escape",
        "\u{7f}" => "Delete",
        " " => "space",
        name => name,
    }
}

/// Convert a GTK accel string like "<Primary>c" to display format like "Ctrl+C".
pub(crate) fn accel_to_display(accel: &str) -> String {
    if accel.is_empty() {
        return String::new();
    }

    let mut parts = Vec::new();
    let mut remaining = accel;

    while remaining.starts_with('<') {
        if let Some(end) = remaining.find('>') {
            let tag = &remaining[1..end];
            match tag {
                "Primary" | "Control" | "Ctrl" => parts.push("Ctrl".to_string()),
                "Shift" => parts.push("Shift".to_string()),
                "Alt" => parts.push("Alt".to_string()),
                "Super" => parts.push("Super".to_string()),
                "Meta" => parts.push("Meta".to_string()),
                other => parts.push(other.to_string()),
            }
            remaining = &remaining[end + 1..];
        } else {
            break;
        }
    }

    // remaining is the key name
    if !remaining.is_empty() {
        // Capitalize single letters, keep named keys as-is
        let key = if remaining.len() == 1 {
            remaining.to_uppercase()
        } else {
            // Map common key names to nicer display
            match remaining {
                "Return" => "Enter".to_string(),
                "space" => "Space".to_string(),
                "plus" => "+".to_string(),
                "minus" => "-".to_string(),
                "equal" => "=".to_string(),
                other => other.to_string(),
            }
        };
        parts.push(key);
    }

    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(combo: &[&str]) -> String {
        let combos = vec![combo.iter().map(|k| k.to_string()).collect::<Vec<_>>()];
        let value = zvariant::Value::from(combos).try_to_owned().unwrap();
        parse_dbusmenu_shortcut(&HashMap::from([("shortcut".to_string(), value)]))
    }

    #[test]
    fn a_key_given_as_its_character_has_its_name() {
        assert_eq!(shown(&["Shift", "\u{1b}"]), "Shift+Escape");
        assert_eq!(shown(&["Control", "Shift", "\u{7f}"]), "Ctrl+Shift+Delete");
        assert_eq!(shown(&["Control", "c"]), "Ctrl+c");
        assert_eq!(shown(&["F11"]), "F11");
    }
}
