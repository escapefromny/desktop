//! No XKB option reassigns a modifier. cabbie remaps modifiers itself and
//! assumes the stock layout underneath; an option such as `ctrl:swapcaps`
//! or `altwin:swap_alt_win` silently breaks Cmd-C and friends.
//!
//! Sources, in order of how much they matter:
//! - GNOME's `org.gnome.desktop.input-sources xkb-options`, which is what
//!   the session's keymap is built from (fail);
//! - the system default that localed keeps, `/etc/default/keyboard` on
//!   Debian and Ubuntu and `/etc/X11/xorg.conf.d/00-keyboard.conf`
//!   elsewhere, used by the console, the login screen and new users (warn).

use std::path::Path;

use super::gsettings;
use crate::doctor::parse::gvariant;
use crate::doctor::report::Finding;
use crate::doctor::system::System;

const NAME: &str = "xkb options";
const GNOME_FIX: &str = "remove them in Settings > Keyboard, or \
    `gsettings set org.gnome.desktop.input-sources xkb-options \"[]\"`";

/// Option groups that move or redefine a modifier.
const MODIFIER_GROUPS: [&str; 6] = ["altwin", "ctrl", "caps", "shift", "lv3", "lv5"];

/// `compose:` targets that are modifier keys.
const COMPOSE_ON_MODIFIER: [&str; 6] = ["ralt", "lwin", "rwin", "lctrl", "rctrl", "caps"];

/// Whether an option reassigns a modifier.
pub fn reassigns_modifier(option: &str) -> bool {
    match option.split_once(':') {
        Some(("compose", target)) => COMPOSE_ON_MODIFIER.iter().any(|t| target.starts_with(t)),
        Some((group, _)) => MODIFIER_GROUPS.contains(&group),
        None => false,
    }
}

/// `XKBOPTIONS="a,b"` from keyboard(5).
pub fn parse_default_keyboard(text: &str) -> Vec<String> {
    let value = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("XKBOPTIONS="))
        .next_back()
        .unwrap_or("");
    split(value.trim().trim_matches(['"', '\'']))
}

/// `Option "XkbOptions" "a,b"` lines of an xorg.conf InputClass section.
pub fn parse_xorg(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let words: Vec<&str> = l.split('"').collect();
            // [`Option `, `XkbOptions`, ` `, `a,b`, ``]
            (words.len() >= 4
                && words[0].trim() == "Option"
                && words[1].eq_ignore_ascii_case("XkbOptions"))
            .then(|| split(words[3]))
        })
        .flatten()
        .collect()
}

fn split(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|o| !o.is_empty())
        .map(str::to_owned)
        .collect()
}

fn bad(options: &[String]) -> Vec<&str> {
    options
        .iter()
        .map(String::as_str)
        .filter(|o| reassigns_modifier(o))
        .collect()
}

pub fn check(sys: &dyn System) -> Finding {
    let gnome = gsettings(sys, "org.gnome.desktop.input-sources", "xkb-options");
    let gnome = match gnome.map(|raw| gvariant::strings(&raw).ok_or(raw)) {
        Ok(Ok(options)) => options,
        Ok(Err(raw)) => {
            return Finding::warn(
                NAME,
                format!("cannot parse xkb-options value {raw}"),
                GNOME_FIX,
            );
        }
        Err(e) => {
            return Finding::warn(
                NAME,
                format!("cannot read GNOME's xkb-options: {e}"),
                GNOME_FIX,
            );
        }
    };
    let found = bad(&gnome);
    if !found.is_empty() {
        return Finding::fail(
            NAME,
            format!(
                "GNOME sets {}, which reassigns modifiers cabbie remaps",
                found.join(", ")
            ),
            GNOME_FIX,
        );
    }
    let system = [
        (
            "/etc/default/keyboard",
            parse_default_keyboard as fn(&str) -> Vec<String>,
        ),
        ("/etc/X11/xorg.conf.d/00-keyboard.conf", parse_xorg),
    ];
    for (path, parse) in system {
        let Ok(text) = sys.read_file(Path::new(path)) else {
            continue;
        };
        let options = parse(&text);
        let found = bad(&options);
        if !found.is_empty() {
            return Finding::warn(
                NAME,
                format!(
                    "{path} sets {}; the login screen and new sessions inherit it",
                    found.join(", ")
                ),
                format!("remove them from {path}"),
            );
        }
    }
    let note = if gnome.is_empty() {
        "none set".to_owned()
    } else {
        format!("{} only", gnome.join(", "))
    };
    Finding::pass(NAME, format!("no modifier-reassigning options ({note})"))
}

#[cfg(test)]
mod tests;
