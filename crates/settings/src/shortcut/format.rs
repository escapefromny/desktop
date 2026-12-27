//! macOS-friendly formatting of GNOME accelerator strings.

/// Formats a GSettings binding array (`&[String]`) for display (`"Disabled"` when empty).
pub fn format_binding(accels: &[String]) -> String {
    match accels.first() {
        Some(first) if !first.trim().is_empty() => format_accelerator(first),
        _ => "Disabled".to_owned(),
    }
}

/// Formats a GNOME accelerator string (e.g. `"<Control><Alt><Super>q"`, `"XF86LaunchA"`)
/// into a macOS-friendly display label (e.g. `"⌃⌥⌘Q"`, `"Mission Control"`).
pub fn format_accelerator(accel: &str) -> String {
    let trimmed = accel.trim();
    if trimmed.is_empty() {
        return "Disabled".to_owned();
    }

    let mut rest = trimmed;
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut super_key = false;

    while rest.starts_with('<') {
        let Some(end) = rest.find('>') else {
            break;
        };
        match rest[1..end].to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "primary" => ctrl = true,
            "alt" | "mod1" => alt = true,
            "shift" => shift = true,
            "super" | "meta" | "mod4" => super_key = true,
            _ => {}
        }
        rest = &rest[end + 1..];
    }

    let mut out = String::new();
    if ctrl {
        out.push('⌃');
    }
    if alt {
        out.push('⌥');
    }
    if shift {
        out.push('⇧');
    }
    if super_key {
        out.push('⌘');
    }
    out.push_str(&format_keysym(rest));
    out
}

fn format_keysym(keysym: &str) -> String {
    match keysym {
        "XF86LaunchA" => "Mission Control".to_owned(),
        "XF86LaunchB" => "Launchpad".to_owned(),
        "Return" => "↩".to_owned(),
        "Tab" => "⇥".to_owned(),
        "BackSpace" => "⌫".to_owned(),
        "Delete" => "⌦".to_owned(),
        "Escape" => "⎋".to_owned(),
        "space" => "Space".to_owned(),
        "Up" => "↑".to_owned(),
        "Down" => "↓".to_owned(),
        "Left" => "←".to_owned(),
        "Right" => "→".to_owned(),
        "Page_Up" => "⇞".to_owned(),
        "Page_Down" => "⇟".to_owned(),
        "Home" => "↖".to_owned(),
        "End" => "↘".to_owned(),
        "minus" => "-".to_owned(),
        "equal" => "=".to_owned(),
        "plus" => "+".to_owned(),
        "underscore" => "_".to_owned(),
        "bracketleft" => "[".to_owned(),
        "bracketright" => "]".to_owned(),
        "braceleft" => "{".to_owned(),
        "braceright" => "}".to_owned(),
        "semicolon" => ";".to_owned(),
        "colon" => ":".to_owned(),
        "apostrophe" => "'".to_owned(),
        "quotedbl" => "\"".to_owned(),
        "comma" => ",".to_owned(),
        "less" => "<".to_owned(),
        "period" => ".".to_owned(),
        "greater" => ">".to_owned(),
        "slash" => "/".to_owned(),
        "question" => "?".to_owned(),
        "backslash" => "\\".to_owned(),
        "bar" => "|".to_owned(),
        "grave" => "`".to_owned(),
        "asciitilde" => "~".to_owned(),
        "exclam" => "!".to_owned(),
        "at" => "@".to_owned(),
        "numbersign" => "#".to_owned(),
        "dollar" => "$".to_owned(),
        "percent" => "%".to_owned(),
        "asciicircum" => "^".to_owned(),
        "ampersand" => "&".to_owned(),
        "asterisk" => "*".to_owned(),
        "parenleft" => "(".to_owned(),
        "parenright" => ")".to_owned(),
        other if other.len() == 1 => other.to_ascii_uppercase(),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_accelerators_in_macos_style() {
        assert_eq!(format_accelerator("<Control><Alt><Super>q"), "⌃⌥⌘Q");
        assert_eq!(format_accelerator("<Control><Shift><Alt><Super>h"), "⌃⌥⇧⌘H");
        assert_eq!(format_accelerator("XF86LaunchA"), "Mission Control");
        assert_eq!(format_accelerator("XF86LaunchB"), "Launchpad");
        assert_eq!(format_accelerator("<Super>space"), "⌘Space");
        assert_eq!(format_binding(&[]), "Disabled");
        assert_eq!(format_binding(&["<Super>Return".into()]), "⌘↩");
        assert_eq!(format_accelerator("<Control><Shift>plus"), "⌃⇧+");
        assert_eq!(format_accelerator("<Alt>question"), "⌥?");
        assert_eq!(format_accelerator("<Super>asciitilde"), "⌘~");
    }
}
