//! The udev rule: `SUBSYSTEM=="input"` and `KERNEL=="uinput"` both get
//! `GROUP="input", MODE="0660", TAG+="uaccess"` (keys.md, Permissions and
//! install), and the device nodes actually carry it.

use std::path::Path;

use super::accounts::{INPUT_GROUP, input_gid};
use super::overlaid;
use crate::doctor::INSTALL;
use crate::doctor::parse::udev::{self, Rule};
use crate::doctor::report::Finding;
use crate::doctor::system::System;

const NAME: &str = "udev rule";

/// udev's rule directories, highest priority first (udev(7)).
pub const RULE_DIRS: [&str; 5] = [
    "/etc/udev/rules.d",
    "/run/udev/rules.d",
    "/usr/local/lib/udev/rules.d",
    "/usr/lib/udev/rules.d",
    "/lib/udev/rules.d",
];

/// systemd applies the `uaccess` tag in this file, so a rule setting the
/// tag must sort before it.
const SEAT_LATE: &str = "73-seat-late.rules";

/// A device class the rule must cover: its required match and the extra
/// matches that do not narrow it in a way that matters.
struct Target {
    label: &'static str,
    key: &'static str,
    value: &'static str,
    allowed: &'static [(&'static str, &'static str)],
}

const INPUT: Target = Target {
    label: "SUBSYSTEM==\"input\"",
    key: "SUBSYSTEM",
    value: "input",
    allowed: &[("KERNEL", "event*")],
};

const UINPUT: Target = Target {
    label: "KERNEL==\"uinput\"",
    key: "KERNEL",
    value: "uinput",
    allowed: &[("SUBSYSTEM", "misc")],
};

/// Whether `rule` grants `target` the spec's group, mode and tag.
fn grants(rule: &Rule, target: &Target) -> bool {
    let matches_target = rule
        .pairs
        .iter()
        .any(|p| p.key == target.key && p.op == "==" && p.value == target.value);
    let only_harmless_matches = rule.pairs.iter().filter(|p| p.is_match()).all(|p| {
        (p.key == target.key && p.op == "==" && p.value == target.value)
            || p.key == "ACTION"
            || target
                .allowed
                .iter()
                .any(|(k, v)| p.key == *k && p.op == "==" && p.value == *v)
    });
    let assigns = |key, value: &dyn Fn(&str) -> bool| {
        rule.find(key, &["=", ":="])
            .is_some_and(|p| value(&p.value))
    };
    let tagged = rule
        .pairs
        .iter()
        .any(|p| p.key == "TAG" && matches!(p.op.as_str(), "+=" | "=") && p.value == "uaccess");
    matches_target
        && only_harmless_matches
        && assigns("GROUP", &|v| v == INPUT_GROUP)
        && assigns("MODE", &|v| u32::from_str_radix(v, 8) == Ok(0o660))
        && tagged
}

/// The first rule file and line granting `target`, among `files` (the
/// effective rule files in the order udev applies them).
fn find(sys: &dyn System, files: &[String], target: &Target) -> Option<(String, usize)> {
    files.iter().find_map(|path| {
        let text = sys.read_file(Path::new(path)).ok()?;
        udev::parse(&text)
            .iter()
            .find(|r| grants(r, target))
            .map(|r| (path.clone(), r.line))
    })
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Device nodes that do not carry the rule's group and mode.
fn wrong_nodes(sys: &dyn System, gid: u32) -> Vec<String> {
    let mut nodes = vec!["/dev/uinput".to_owned()];
    let mut events = super::names_with_suffix(sys, "/dev/input", "");
    events.retain(|n| n.starts_with("event"));
    nodes.extend(events.into_iter().map(|n| format!("/dev/input/{n}")));
    nodes
        .into_iter()
        .filter(|n| {
            sys.stat(Path::new(n))
                .is_ok_and(|s| s.gid != gid || s.mode & 0o777 != 0o660)
        })
        .collect()
}

pub fn check(sys: &dyn System) -> Finding {
    let files = overlaid(sys, &RULE_DIRS, ".rules");
    let input = find(sys, &files, &INPUT);
    let uinput = find(sys, &files, &UINPUT);
    let missing: Vec<&str> = [(&input, INPUT.label), (&uinput, UINPUT.label)]
        .into_iter()
        .filter(|(found, _)| found.is_none())
        .map(|(_, label)| label)
        .collect();
    let (Some(input), Some(uinput)) = (input, uinput) else {
        return Finding::fail(
            NAME,
            format!(
                "no rule gives {} GROUP=\"input\", MODE=\"0660\", TAG+=\"uaccess\"",
                missing.join(" or ")
            ),
            format!("{INSTALL} (installs /etc/udev/rules.d/70-cabbie-input.rules)"),
        );
    };
    let late: Vec<&str> = [&input.0, &uinput.0]
        .into_iter()
        .map(|p| file_name(p))
        .filter(|n| *n >= SEAT_LATE)
        .collect();
    if let Some(name) = late.first() {
        return Finding::fail(
            NAME,
            format!("{name} sorts after {SEAT_LATE}, so its uaccess tag is never applied"),
            "rename it to sort before 73 (cabbie's is 70-cabbie-input.rules)",
        );
    }
    let place = if input.0 == uinput.0 {
        input.0.clone()
    } else {
        format!("{} and {}", input.0, uinput.0)
    };
    let wrong = input_gid(sys)
        .map(|gid| wrong_nodes(sys, gid))
        .unwrap_or_default();
    match wrong.first() {
        None => Finding::pass(NAME, format!("{place} grants input and uinput")),
        Some(node) => Finding::warn(
            NAME,
            format!(
                "{place} is installed, but {node}{} is not input 0660 yet",
                if wrong.len() > 1 { " (and others)" } else { "" }
            ),
            "`sudo udevadm control --reload && sudo udevadm trigger`, or reboot",
        ),
    }
}

#[cfg(test)]
mod tests;
