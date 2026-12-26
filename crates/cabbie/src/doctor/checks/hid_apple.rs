//! hid_apple's `fnmode` is 1, media keys first with F1-F12 on Fn, as on a
//! Mac, now and at boot. The kernel drives Apple keyboards, and others in
//! Mac mode (a Keychron's, say), with hid_apple, whose default (3, auto)
//! puts F1-F12 first on keyboards that are not Apple-made.

use std::path::Path;

use super::overlaid;
use crate::doctor::INSTALL;
use crate::doctor::report::Finding;
use crate::doctor::system::System;

const NAME: &str = "hid_apple";

/// The modprobe.d file the installer puts there.
pub const CONF: &str = "/etc/modprobe.d/cabbie-hid-apple.conf";

/// What the installer puts in [`CONF`].
const SHIPPED: &str = include_str!("../../../../../install/hid-apple.conf");

/// The live setting, there while the module is loaded.
pub const PARAM: &str = "/sys/module/hid_apple/parameters/fnmode";

/// The driver's directory, with an entry per device it drives.
pub const DRIVER: &str = "/sys/bus/hid/drivers/apple";

/// modprobe.d(5) directories, highest priority first.
const DIRS: [&str; 5] = [
    "/etc/modprobe.d",
    "/run/modprobe.d",
    "/usr/local/lib/modprobe.d",
    "/usr/lib/modprobe.d",
    "/lib/modprobe.d",
];

/// The `fnmode` a modprobe.d file gives hid_apple, the last one if it
/// sets it more than once: `options hid_apple fnmode=N` (or `hid-apple`),
/// `#` starting a comment line.
pub fn fnmode_option(text: &str) -> Option<String> {
    let mut found = None;
    for line in text.lines().map(str::trim) {
        let mut words = line.split_whitespace();
        if words.next() != Some("options")
            || words.next().map(|m| m.replace('-', "_")).as_deref() != Some("hid_apple")
        {
            continue;
        }
        for word in words {
            if let Some(value) = word.strip_prefix("fnmode=") {
                found = Some(value.to_owned());
            }
        }
    }
    found
}

/// The file and value that set `fnmode` when the module next loads: the
/// last setting in the order modprobe reads the files.
fn at_boot(sys: &dyn System) -> Option<(String, String)> {
    overlaid(sys, &DIRS, ".conf")
        .into_iter()
        .filter_map(|path| {
            let value = fnmode_option(&sys.read_file(Path::new(&path)).ok()?)?;
            Some((path, value))
        })
        .last()
}

/// The names of the keyboards hid_apple drives now, each once.
fn keyboards(sys: &dyn System) -> Vec<String> {
    let mut entries = sys.list_dir(Path::new(DRIVER)).unwrap_or_default();
    entries.sort();
    let mut names: Vec<String> = Vec::new();
    for entry in entries.iter().filter(|e| e.contains(':')) {
        let uevent = sys
            .read_file(&Path::new(DRIVER).join(entry).join("uevent"))
            .unwrap_or_default();
        let name = uevent
            .lines()
            .find_map(|l| l.strip_prefix("HID_NAME="))
            .filter(|n| !n.is_empty())
            .unwrap_or(entry)
            .to_owned();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn meaning(value: &str) -> &'static str {
    match value {
        "0" => "Fn disabled",
        "1" => "media keys first",
        "2" => "F1-F12 first",
        "3" => "auto: F1-F12 first on keyboards not made by Apple",
        _ => "not a mode hid_apple knows",
    }
}

pub fn check(sys: &dyn System) -> Finding {
    let differs = sys
        .read_file(Path::new(CONF))
        .is_ok_and(|text| text != SHIPPED);
    let differs_finding = || {
        Finding::warn(
            NAME,
            format!("{CONF} differs from cabbie's hid-apple.conf"),
            format!("{INSTALL} (replaces it)"),
        )
    };
    let Ok(live) = sys.read_file(Path::new(PARAM)) else {
        if differs {
            return differs_finding();
        }
        return Finding::pass(NAME, "hid_apple is not loaded, so no keyboard needs fnmode");
    };
    let live = live.trim();
    let keyboards = keyboards(sys);
    let used_by = if keyboards.is_empty() {
        String::new()
    } else {
        format!(" for {}", keyboards.join(", "))
    };
    if live != "1" {
        let reason = format!(
            "fnmode is {live} ({}){used_by}; a Mac puts media keys first",
            meaning(live)
        );
        let fix = format!("{INSTALL} (installs {CONF} and sets fnmode=1 now)");
        return if keyboards.is_empty() {
            Finding::warn(NAME, reason, fix)
        } else {
            Finding::fail(NAME, reason, fix)
        };
    }
    match at_boot(sys) {
        None => Finding::warn(
            NAME,
            "fnmode is 1 now, but no modprobe.d file sets it for the next boot",
            format!("{INSTALL} (installs {CONF})"),
        ),
        Some((path, value)) if value != "1" => Finding::warn(
            NAME,
            format!(
                "fnmode is 1 now, but {path} sets it to {value} ({}) at boot",
                meaning(&value)
            ),
            if path == CONF {
                format!("{INSTALL} (replaces it)")
            } else {
                format!("remove the fnmode option from {path}")
            },
        ),
        Some(_) if differs => differs_finding(),
        Some((path, _)) => Finding::pass(
            NAME,
            format!("fnmode is 1 (media keys first){used_by}, set at boot by {path}"),
        ),
    }
}

#[cfg(test)]
mod tests;
