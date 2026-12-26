//! The libinput quirk marking cabbie's output keyboard
//! `AttrKeyboardIntegration=internal`, so disable-while-typing pairs it
//! with the touchpad.

use std::path::Path;

use super::names_with_suffix;
use crate::doctor::INSTALL;
use crate::doctor::OUTPUT_KEYBOARD;
use crate::doctor::parse::glob::glob;
use crate::doctor::parse::ini::{self, Section};
use crate::doctor::report::Finding;
use crate::doctor::system::System;

const NAME: &str = "libinput quirk";
const KEY: &str = "AttrKeyboardIntegration";

/// libinput's own quirks directory.
pub const DATA_DIR: &str = "/usr/share/libinput";

/// The local quirks file, read after every file in [`DATA_DIR`].
pub const LOCAL: &str = "/etc/libinput/local-overrides.quirks";

/// Whether every `Match*` key of `section` is one doctor can evaluate and
/// selects cabbie's output keyboard. A section with no match, or with a
/// match on something doctor cannot know (vendor, DMI, ...), does not
/// count.
fn selects_output_keyboard(section: &Section) -> bool {
    let mut any = false;
    for (key, value) in section.matches() {
        any = true;
        let hit = match key {
            "MatchName" => glob(value, OUTPUT_KEYBOARD),
            "MatchUdevType" => value == "keyboard",
            _ => false,
        };
        if !hit {
            return false;
        }
    }
    any
}

/// The quirks files in the order libinput reads them.
fn files(sys: &dyn System) -> Vec<String> {
    let mut files: Vec<String> = names_with_suffix(sys, DATA_DIR, ".quirks")
        .into_iter()
        .map(|n| format!("{DATA_DIR}/{n}"))
        .collect();
    files.push(LOCAL.to_owned());
    files
}

pub fn check(sys: &dyn System) -> Finding {
    // The last applicable section setting the key wins.
    let mut winner: Option<(String, String, String)> = None;
    for path in files(sys) {
        let Ok(text) = sys.read_file(Path::new(&path)) else {
            continue;
        };
        for section in ini::parse(&text) {
            if let Some(value) = section
                .get(KEY)
                .filter(|_| selects_output_keyboard(&section))
            {
                winner = Some((path.clone(), section.name.clone(), value.to_owned()));
            }
        }
    }
    let fix = format!("{INSTALL} (adds a [cabbie virtual keyboard] section to {LOCAL})");
    match winner {
        None => Finding::fail(
            NAME,
            format!(
                "no quirk sets {KEY}=internal for \"{OUTPUT_KEYBOARD}\"; disable-while-typing will not work"
            ),
            fix,
        ),
        Some((path, section, value)) if value == "internal" => Finding::pass(
            NAME,
            format!("[{section}] in {path} marks \"{OUTPUT_KEYBOARD}\" internal"),
        ),
        Some((path, section, value)) => Finding::fail(
            NAME,
            format!("[{section}] in {path} sets {KEY}={value} for \"{OUTPUT_KEYBOARD}\""),
            format!("set it to internal, or remove that section and run {fix}"),
        ),
    }
}

#[cfg(test)]
mod tests;
