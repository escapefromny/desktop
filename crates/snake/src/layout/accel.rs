//! Accelerators in the form the extension's keystroke synthesizer reads.

/// `accel` in the form the extension parses: `<Primary>`, `<Shift>`,
/// `<Alt>`, `<Super>` in that order, then a keysym name, a single letter
/// lowercased. Shortcuts dialogs write `<ctrl>`, `<control>` or `<Ctrl>`
/// and may list several accelerators separated by spaces; the first that
/// parses is used (`<ctrl>? <ctrl>question` gives `<Primary>question`).
/// `<Meta>`, `<Hyper>` and `<Release>` do not parse. None when there is
/// none. The rules for a key shown on an item are `crate::accels::token`.
pub(crate) fn canonical(accel: &str) -> Option<String> {
    accel.split_whitespace().find_map(one)
}

/// One accelerator, as `canonical` writes it.
fn one(token: &str) -> Option<String> {
    let mut mods = [false; 4];
    let mut rest = token;
    while let Some(stripped) = rest.strip_prefix('<') {
        let end = stripped.find('>')?;
        let slot = match stripped[..end].to_ascii_lowercase().as_str() {
            "primary" | "control" | "ctrl" => 0,
            "shift" => 1,
            "alt" | "mod1" => 2,
            // Meta and Hyper are not Super: showing either as Super would
            // name a key the app does not bind (r7 section 5).
            "super" => 3,
            _ => return None,
        };
        mods[slot] = true;
        rest = &stripped[end + 1..];
    }
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let key = if rest.len() == 1 { rest.to_ascii_lowercase() } else { rest.to_string() };
    let names = ["<Primary>", "<Shift>", "<Alt>", "<Super>"];
    let prefix: String = names.iter().zip(mods).filter(|(_, on)| *on).map(|(n, _)| *n).collect();
    Some(prefix + &key)
}
