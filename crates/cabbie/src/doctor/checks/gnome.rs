//! The two GNOME settings the install applies, and the EscapeFromNY
//! extension.

use super::{failure, gsettings};
use crate::doctor::EXTENSION_UUID;
use crate::doctor::INSTALL;
use crate::doctor::parse::gvariant;
use crate::doctor::report::Finding;
use crate::doctor::system::System;

/// The installer's keys part applies both settings.
const SETTINGS_FIX: &str = INSTALL;

/// `org.gnome.mutter overlay-key` is `''`, so a lone Ctrl tap (Super in GUI
/// apps) does not open the overview.
pub fn overlay_key(sys: &dyn System) -> Finding {
    const NAME: &str = "overlay-key";
    match gsettings(sys, "org.gnome.mutter", "overlay-key") {
        Err(e) => Finding::warn(
            NAME,
            format!("cannot read org.gnome.mutter overlay-key: {e}"),
            SETTINGS_FIX,
        ),
        Ok(raw) => match gvariant::string(&raw) {
            Some(v) if v.is_empty() => Finding::pass(NAME, "org.gnome.mutter overlay-key is ''"),
            Some(_) => Finding::fail(
                NAME,
                format!(
                    "org.gnome.mutter overlay-key is {raw}, so a lone Ctrl tap opens the overview"
                ),
                SETTINGS_FIX,
            ),
            None => Finding::warn(
                NAME,
                format!("cannot parse overlay-key value {raw}"),
                SETTINGS_FIX,
            ),
        },
    }
}

/// An accelerator reduced to comparable form: lowercase modifier names
/// (with GTK's aliases folded), sorted, then the lowercase key.
fn normalize(accel: &str) -> Option<(Vec<String>, String)> {
    let mut mods = Vec::new();
    let mut rest = accel.trim();
    while let Some(after) = rest.strip_prefix('<') {
        let (name, tail) = after.split_once('>')?;
        let name = name.to_ascii_lowercase();
        mods.push(match name.as_str() {
            "ctrl" | "control" | "primary" => "control".to_owned(),
            _ => name,
        });
        rest = tail;
    }
    mods.sort();
    mods.dedup();
    (!rest.is_empty()).then(|| (mods, rest.to_ascii_lowercase()))
}

/// `org.gnome.shell.keybindings toggle-overview` includes
/// `<Shift><Control>space`, the launcher's default target.
pub fn toggle_overview(sys: &dyn System) -> Finding {
    const NAME: &str = "toggle-overview";
    const WANT: &str = "<Shift><Control>space";
    let raw = match gsettings(sys, "org.gnome.shell.keybindings", "toggle-overview") {
        Ok(raw) => raw,
        Err(e) => {
            return Finding::warn(
                NAME,
                format!("cannot read toggle-overview: {e}"),
                SETTINGS_FIX,
            );
        }
    };
    let Some(accels) = gvariant::strings(&raw) else {
        return Finding::warn(
            NAME,
            format!("cannot parse toggle-overview value {raw}"),
            SETTINGS_FIX,
        );
    };
    if accels.iter().any(|a| normalize(a) == normalize(WANT)) {
        Finding::pass(
            NAME,
            format!("org.gnome.shell.keybindings toggle-overview is {raw}"),
        )
    } else {
        Finding::fail(
            NAME,
            format!(
                "toggle-overview is {raw}, so Cmd-Space (Shift-Ctrl-Space) does not open the overview"
            ),
            SETTINGS_FIX,
        )
    }
}

/// The `Enabled:` and `State:` fields of `gnome-extensions info`.
pub fn parse_info(text: &str) -> (Option<bool>, Option<String>) {
    let field = |key: &str| {
        text.lines()
            .filter_map(|l| l.trim_start().strip_prefix(key))
            .next_back()
            .map(|v| v.trim().to_owned())
    };
    (field("Enabled:").map(|v| v == "Yes"), field("State:"))
}

/// The EscapeFromNY extension is enabled and running.
pub fn extension(sys: &dyn System) -> Finding {
    const NAME: &str = "extension";
    let info = match sys.run("gnome-extensions", &["info", EXTENSION_UUID]) {
        Err(e) => {
            return Finding::warn(
                NAME,
                format!("cannot query GNOME Shell: {e}"),
                "run doctor inside the GNOME session",
            );
        }
        Ok(out) => out,
    };
    if !info.success() {
        if info.stdout.contains("doesn't exist") || info.stderr.contains("doesn't exist") {
            return Finding::fail(
                NAME,
                format!("the EscapeFromNY extension ({EXTENSION_UUID}) is not installed"),
                "install the EscapeFromNY extension",
            );
        }
        let why = failure("gnome-extensions", &info);
        return Finding::warn(
            NAME,
            format!("cannot query GNOME Shell: {why}"),
            "run doctor inside the GNOME session",
        );
    }
    let enable = format!("`gnome-extensions enable {EXTENSION_UUID}`");
    match parse_info(&info.stdout) {
        (Some(true), Some(state)) if state == "ACTIVE" => {
            Finding::pass(NAME, format!("{EXTENSION_UUID} is enabled and active"))
        }
        (Some(true), state) => Finding::fail(
            NAME,
            format!(
                "{EXTENSION_UUID} is enabled but its state is {}",
                state.as_deref().unwrap_or("unknown")
            ),
            "check `journalctl --user -b /usr/bin/gnome-shell` for its error, and that user extensions are not disabled",
        ),
        (Some(false), _) => Finding::fail(
            NAME,
            format!("{EXTENSION_UUID} is installed but disabled"),
            enable,
        ),
        (None, _) => Finding::warn(
            NAME,
            "cannot read the extension's state from `gnome-extensions info`",
            enable,
        ),
    }
}

#[cfg(test)]
mod tests;
