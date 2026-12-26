//! How an item's key reads: cabbie's glyphs when there are any, else the GTK
//! accelerator spelled out. The same table as the extension's
//! `accel-display.ts`, which goes when the in-shell bar does.
use crate::wire::Item;

fn modifier(tag: &str) -> Option<&'static str> {
    Some(match tag.to_ascii_lowercase().as_str() {
        "primary" | "control" | "ctrl" | "ctl" => "Ctrl",
        "shift" | "shft" => "Shift",
        "alt" | "mod1" => "Alt",
        "super" => "Super",
        "meta" => "Meta",
        "hyper" => "Hyper",
        _ => return None,
    })
}

fn named(key: &str) -> Option<&'static str> {
    Some(match key {
        "question" => "?",
        "slash" => "/",
        "comma" => ",",
        "period" => ".",
        "bracketleft" => "[",
        "bracketright" => "]",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "backslash" => "\\",
        "minus" => "-",
        "equal" => "=",
        "plus" => "+",
        "asterisk" => "*",
        "numbersign" => "#",
        "exclam" => "!",
        "at" => "@",
        "dollar" => "$",
        "percent" => "%",
        "asciicircum" => "^",
        "ampersand" => "&",
        "parenleft" => "(",
        "parenright" => ")",
        "underscore" => "_",
        "colon" => ":",
        "less" => "<",
        "greater" => ">",
        "quotedbl" => "\"",
        "bar" => "|",
        "braceleft" => "{",
        "braceright" => "}",
        "asciitilde" => "~",
        "Return" | "KP_Enter" => "Enter",
        "space" | "KP_Space" => "Space",
        "Tab" | "ISO_Left_Tab" => "Tab",
        "BackSpace" => "Backspace",
        "Delete" | "KP_Delete" => "Delete",
        "Escape" => "Esc",
        "Insert" | "KP_Insert" => "Insert",
        "Page_Up" | "Prior" | "KP_Page_Up" | "KP_Prior" => "Page Up",
        "Page_Down" | "Next" | "KP_Page_Down" | "KP_Next" => "Page Down",
        "Home" | "KP_Home" => "Home",
        "End" | "KP_End" => "End",
        "Left" | "KP_Left" => "Left",
        "Right" | "KP_Right" => "Right",
        "Up" | "KP_Up" => "Up",
        "Down" | "KP_Down" => "Down",
        // Told apart from the main keys.
        "KP_Add" => "Num +",
        "KP_Subtract" => "Num -",
        "KP_Multiply" => "Num *",
        "KP_Divide" => "Num /",
        "KP_Decimal" => "Num .",
        "KP_Separator" => "Num ,",
        "KP_Equal" => "Num =",
        _ => return None,
    })
}

fn key(name: &str) -> String {
    if let Some(n) = named(name) {
        return n.into();
    }
    if let Some(d) = name.strip_prefix("KP_").filter(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit()) {
        return format!("Num {d}");
    }
    if name.chars().count() == 1 { name.to_uppercase() } else { name.into() }
}

/// "<Primary><Shift>n" as "Ctrl+Shift+N"; text without `<` is already spelled out.
pub fn spell(accel: &str) -> String {
    if !accel.contains('<') {
        return named(accel).map_or_else(|| accel.into(), Into::into);
    }
    let (mut parts, mut rest) = (vec![], accel);
    while let Some((tag, after)) = rest.strip_prefix('<').and_then(|r| r.split_once('>')) {
        parts.push(modifier(tag).map_or_else(|| tag.to_string(), Into::into));
        rest = after;
    }
    if !rest.is_empty() {
        parts.push(key(rest));
    }
    parts.join("+")
}

pub fn shown(item: &Item) -> String {
    if item.accel_display.is_empty() { spell(&item.accel) } else { item.accel_display.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_accelerators() {
        for (accel, text) in [
            ("", ""),
            ("<Primary><Shift>n", "Ctrl+Shift+N"),
            ("<Control>bracketleft", "Ctrl+["),
            ("<Alt>KP_7", "Alt+Num 7"),
            ("<Super>Page_Up", "Super+Page Up"),
            ("<Weird>F5", "Weird+F5"),
            ("<Shift>", "Shift"),
            ("<broken", "<broken"),
            ("F1", "F1"),
            ("question", "?"),
            ("Ctrl+C", "Ctrl+C"),
        ] {
            assert_eq!(spell(accel), text, "{accel}");
        }
    }

    #[test]
    fn cabbies_glyphs_win() {
        let mut item = Item { accel: "<Primary>c".into(), ..Item::default() };
        assert_eq!(shown(&item), "Ctrl+C");
        item.accel_display = "⌘C".into();
        assert_eq!(shown(&item), "⌘C");
    }
}
