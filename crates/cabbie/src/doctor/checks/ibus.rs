//! When `option_chars` is not `off`: IBus is the active input-method
//! framework and its Unicode entry (Ctrl-Shift-U) works, which is how
//! cabbie types Option characters.

use cabbie_config::settings::OptionChars;

use super::gsettings;
use crate::doctor::parse::gvariant;
use crate::doctor::report::Finding;
use crate::doctor::system::{Process, System};

const NAME: &str = "ibus";

/// The character the interactive test asks for, and its code point.
pub const TEST_CHAR: &str = "é";
pub const TEST_HEX: &str = "e9";

/// The question asked on the terminal.
pub fn question() -> String {
    format!(
        "IBus test: press Ctrl-Shift-U, type {TEST_HEX}, press Space, then Enter \
         (you should see {TEST_CHAR}): "
    )
}

/// How `option_chars` was resolved for the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionCharsSource {
    pub value: OptionChars,
    /// Set when the config could not be read and the default was assumed.
    pub note: Option<String>,
}

fn named(processes: &[Process], name: &str) -> bool {
    processes.iter().any(|p| {
        p.comm == name
            || p.cmdline
                .first()
                .is_some_and(|a| a.rsplit('/').next() == Some(name))
    })
}

/// Everything short of typing: the daemon runs, no other framework does,
/// and GNOME's `gtk-im-module` is the default (IBus) or `ibus`.
fn framework(sys: &dyn System) -> Result<(), Finding> {
    let processes = sys.processes().map_err(|e| {
        Finding::warn(
            NAME,
            format!("cannot list processes: {e}"),
            "check /proc is mounted",
        )
    })?;
    if !named(&processes, "ibus-daemon") {
        return Err(Finding::fail(
            NAME,
            "ibus-daemon is not running, so Option characters fall through to Alt",
            "select IBus as the input method (`im-config -n ibus` on Ubuntu) and log in again",
        ));
    }
    if let Some(other) = ["fcitx5", "fcitx"]
        .into_iter()
        .find(|n| named(&processes, n))
    {
        return Err(Finding::fail(
            NAME,
            format!("{other} is running alongside IBus and takes over Ctrl-Shift-U"),
            "make IBus the only input method (`im-config -n ibus` on Ubuntu) and log in again",
        ));
    }
    let im = gsettings(sys, "org.gnome.desktop.interface", "gtk-im-module").map_err(|e| {
        Finding::warn(
            NAME,
            format!("cannot read gtk-im-module: {e}"),
            "run doctor inside the GNOME session",
        )
    })?;
    match gvariant::string(&im).as_deref() {
        Some("" | "ibus") => {}
        _ => {
            return Err(Finding::fail(
                NAME,
                format!("org.gnome.desktop.interface gtk-im-module is {im}, not IBus"),
                "`gsettings reset org.gnome.desktop.interface gtk-im-module`",
            ));
        }
    }
    match sys
        .env("GTK_IM_MODULE")
        .filter(|v| !v.is_empty() && v != "ibus")
    {
        Some(v) => Err(Finding::warn(
            NAME,
            format!("GTK_IM_MODULE={v} in this session overrides IBus for GTK apps"),
            "unset GTK_IM_MODULE (check ~/.profile and ~/.config/environment.d)",
        )),
        None => Ok(()),
    }
}

pub fn check(sys: &dyn System, interactive: bool, option_chars: &OptionCharsSource) -> Finding {
    if option_chars.value == OptionChars::Off {
        return Finding::pass(NAME, "option_chars is off; IBus is not needed");
    }
    let assumed = option_chars
        .note
        .as_ref()
        .map(|n| format!(" (assumed option_chars = us: {n})"))
        .unwrap_or_default();
    if let Err(f) = framework(sys) {
        return Finding {
            reason: format!("{}{assumed}", f.reason),
            ..f
        };
    }
    if !interactive {
        return Finding::pass(
            NAME,
            format!("ibus-daemon is running and GNOME uses IBus{assumed}"),
        );
    }
    let Some(line) = sys.prompt(&question()) else {
        return Finding::pass(
            NAME,
            format!(
                "ibus-daemon is running and GNOME uses IBus; no terminal to run the typing test{assumed}"
            ),
        );
    };
    let typed = line.trim();
    if typed == TEST_CHAR {
        Finding::pass(
            NAME,
            format!("IBus Unicode entry typed {TEST_CHAR}{assumed}"),
        )
    } else {
        Finding::fail(
            NAME,
            format!("IBus Unicode entry typed {typed:?}, not {TEST_CHAR:?}{assumed}"),
            "check IBus's Unicode shortcut is Ctrl-Shift-U (`ibus-setup`, Emoji tab) and that this terminal uses IBus",
        )
    }
}

#[cfg(test)]
mod tests;
