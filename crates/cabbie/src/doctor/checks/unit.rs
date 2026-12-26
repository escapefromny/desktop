//! `cabbie.service`: a systemd user unit with
//! `WantedBy=graphical-session.target`, `Restart=on-failure` and
//! `TimeoutStopSec=5`, installed and enabled.

use std::path::Path;

use super::query;
use crate::doctor::parse::ini;
use crate::doctor::report::Finding;
use crate::doctor::system::System;
use crate::doctor::{BINARY, INSTALL, UNIT};

const NAME: &str = "cabbie.service";

/// The properties `systemctl --user show` reports for the unit.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Props {
    pub load: String,
    pub file_state: String,
    pub active: String,
    pub fragment: String,
}

/// Parses `systemctl show -p ...` output (`Key=value` lines).
pub fn parse_show(text: &str) -> Props {
    let mut props = Props::default();
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        let slot = match key {
            "LoadState" => &mut props.load,
            "UnitFileState" => &mut props.file_state,
            "ActiveState" => &mut props.active,
            "FragmentPath" => &mut props.fragment,
            _ => continue,
        };
        *slot = value.trim().to_owned();
    }
    props
}

/// What is wrong with a unit file's contents, if anything.
pub fn unit_problems(text: &str) -> Vec<String> {
    let sections = ini::parse(text);
    let values = |section: &str, key: &str| -> Vec<String> {
        // An empty assignment resets a list (systemd.unit(5)).
        let mut out = Vec::new();
        for s in sections.iter().filter(|s| s.name == section) {
            for v in s.all(key) {
                if v.is_empty() {
                    out.clear();
                }
                out.extend(v.split_whitespace().map(str::to_owned));
            }
        }
        out
    };
    let mut problems = Vec::new();
    if !values("Install", "WantedBy")
        .iter()
        .any(|v| v == "graphical-session.target")
    {
        problems.push("no WantedBy=graphical-session.target".to_owned());
    }
    if values("Service", "Restart").last().map(String::as_str) != Some("on-failure") {
        problems.push("Restart is not on-failure".to_owned());
    }
    // A single value, not a list: the last assignment wins, and an empty
    // one resets it to systemd's default.
    let timeout = sections
        .iter()
        .filter(|s| s.name == "Service")
        .flat_map(|s| s.all("TimeoutStopSec"))
        .last();
    if !timeout.is_some_and(is_five_seconds) {
        problems.push("TimeoutStopSec is not 5".to_owned());
    }
    if values("Service", "ExecStart").is_empty() {
        problems.push("no ExecStart".to_owned());
    }
    problems
}

/// Whether a systemd time span (systemd.time(7)) is written as 5 seconds:
/// `5`, which `TimeoutStopSec` reads as seconds, or `5` and a seconds unit
/// (`s`, `sec`, `second`, `seconds`), with or without spaces between them.
/// Other spans that also come to 5 s, such as `5000ms` or `2s 3s`, are
/// reported as not 5; the installer fixes those like any other.
fn is_five_seconds(span: &str) -> bool {
    span.strip_prefix('5')
        .map(str::trim_start)
        .is_some_and(|unit| matches!(unit, "" | "s" | "sec" | "second" | "seconds"))
}

/// The program `ExecStart` runs, without systemd's `-@:+!` prefixes.
fn exec_program(text: &str) -> Option<String> {
    let sections = ini::parse(text);
    let line = sections
        .iter()
        .filter(|s| s.name == "Service")
        .flat_map(|s| s.all("ExecStart"))
        .last()?;
    let program = line.split_whitespace().next()?;
    Some(
        program
            .trim_start_matches(['-', '@', ':', '+', '!'])
            .to_owned(),
    )
}

pub fn check(sys: &dyn System) -> Finding {
    let args = [
        "--user",
        "show",
        UNIT,
        "--property=LoadState,UnitFileState,ActiveState,FragmentPath",
    ];
    let props = match query(sys, "systemctl", &args) {
        Ok(text) => parse_show(&text),
        Err(e) => {
            return Finding::warn(
                NAME,
                format!("cannot query systemd: {e}"),
                "run doctor inside the desktop session",
            );
        }
    };
    match props.load.as_str() {
        "loaded" => {}
        "masked" => {
            return Finding::fail(
                NAME,
                "the unit is masked",
                format!("`systemctl --user unmask {UNIT}`"),
            );
        }
        "not-found" | "" => return Finding::fail(NAME, "not installed", INSTALL),
        other => {
            return Finding::fail(
                NAME,
                format!("the unit did not load (LoadState={other})"),
                INSTALL,
            );
        }
    }
    let text = match sys.read_file(Path::new(&props.fragment)) {
        Ok(text) => text,
        Err(e) => {
            return Finding::fail(
                NAME,
                format!("cannot read {}: {e}", props.fragment),
                INSTALL,
            );
        }
    };
    let problems = unit_problems(&text);
    if !problems.is_empty() {
        return Finding::fail(
            NAME,
            format!("{}: {}", props.fragment, problems.join(", ")),
            INSTALL,
        );
    }
    if props.file_state != "enabled" {
        return Finding::fail(
            NAME,
            format!("{} is installed but {}", props.fragment, props.file_state),
            format!("`systemctl --user enable --now {UNIT}`"),
        );
    }
    if let Some(program) = exec_program(&text).filter(|p| sys.stat(Path::new(p)).is_err()) {
        let fix = if program == BINARY {
            INSTALL.to_owned()
        } else {
            format!("install {program}")
        };
        return Finding::fail(
            NAME,
            format!("ExecStart runs {program}, which does not exist"),
            fix,
        );
    }
    if props.active != "active" {
        return Finding::warn(
            NAME,
            format!("enabled but {}", props.active),
            format!("`systemctl --user start {UNIT}`; see `journalctl --user -u {UNIT}`"),
        );
    }
    Finding::pass(NAME, format!("{} is enabled and running", props.fragment))
}

#[cfg(test)]
mod tests;
