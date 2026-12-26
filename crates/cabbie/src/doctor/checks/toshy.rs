//! Toshy is not running. Two remappers grabbing the same keyboards fight
//! over every key. Detected by process and unit names only.

use super::query;
use crate::doctor::report::Finding;
use crate::doctor::system::{Process, System};

const NAME: &str = "toshy";

/// Name fragments that identify Toshy's processes: Toshy itself and its
/// keymapper.
const MARKERS: [&str; 2] = ["toshy", "xwaykeyz"];

fn marked(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    MARKERS.iter().any(|m| text.contains(m))
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Whether a program runs the script named by its arguments: Python, a
/// POSIX shell, or `env` in front of one of them.
fn is_interpreter(program: &str) -> bool {
    let program = base(program);
    program.starts_with("python")
        || program.starts_with("pypy")
        || matches!(program, "sh" | "bash" | "dash" | "zsh" | "env")
}

/// The script an interpreter command line runs: the first argument that
/// is neither an option nor another interpreter (`env python3 -u x.py`).
fn script(args: &[String]) -> Option<&str> {
    args.iter()
        .map(String::as_str)
        .find(|a| !a.starts_with('-') && !is_interpreter(a))
}

/// Whether a process is Toshy's: its kernel name or its program names
/// Toshy, or its program is an interpreter whose script does. Arguments of
/// any other program are not looked at, so `grep toshy` or an editor on a
/// Toshy file does not count.
pub fn is_toshy(p: &Process) -> bool {
    if marked(&p.comm) {
        return true;
    }
    let Some((program, args)) = p.cmdline.split_first() else {
        return false;
    };
    marked(base(program))
        || (is_interpreter(program) && script(args).is_some_and(|s| marked(base(s))))
}

/// Unit names from `systemctl list-units`/`list-unit-files --plain
/// --no-legend` output whose second (`list-unit-files`) or third
/// (`list-units`) column equals `state`.
pub fn units_in_state(text: &str, column: usize, state: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let cols: Vec<&str> = l.split_whitespace().collect();
            (cols.len() > column && cols[column] == state).then(|| cols[0].to_owned())
        })
        .collect()
}

/// `(scope flag, command prefix for the fix)` for user and system units.
const SCOPES: [(Option<&str>, &str); 2] = [
    (Some("--user"), "systemctl --user"),
    (None, "sudo systemctl"),
];

fn units(sys: &dyn System, verb: &str, column: usize, state: &str) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    for (flag, fix) in SCOPES {
        let mut args: Vec<&str> = flag.into_iter().collect();
        args.extend([verb, "--all", "--plain", "--no-legend", "toshy*"]);
        if verb == "list-unit-files" {
            args.retain(|a| *a != "--all");
        }
        if let Ok(text) = query(sys, "systemctl", &args) {
            found.extend(
                units_in_state(&text, column, state)
                    .into_iter()
                    .map(|u| (u, fix)),
            );
        }
    }
    found
}

fn disable(units: &[(String, &str)]) -> String {
    let cmds: Vec<String> = units
        .iter()
        .map(|(u, fix)| format!("`{fix} disable --now {u}`"))
        .collect();
    cmds.join(", ")
}

pub fn check(sys: &dyn System) -> Finding {
    let active = units(sys, "list-units", 2, "active");
    if !active.is_empty() {
        let names: Vec<&str> = active.iter().map(|(u, _)| u.as_str()).collect();
        return Finding::fail(
            NAME,
            format!("Toshy is running ({})", names.join(", ")),
            disable(&active),
        );
    }
    let processes = match sys.processes() {
        Ok(p) => p,
        Err(e) => {
            return Finding::warn(
                NAME,
                format!("cannot list processes: {e}"),
                "check /proc is mounted",
            );
        }
    };
    if let Some(p) = processes.iter().find(|p| is_toshy(p)) {
        let what = p.cmdline.first().map_or(p.comm.as_str(), |a| base(a));
        return Finding::fail(
            NAME,
            format!("Toshy is running (pid {}, {what})", p.pid),
            format!("stop it (`kill {}`) and disable whatever starts it", p.pid),
        );
    }
    let enabled = units(sys, "list-unit-files", 1, "enabled");
    if !enabled.is_empty() {
        let names: Vec<&str> = enabled.iter().map(|(u, _)| u.as_str()).collect();
        return Finding::warn(
            NAME,
            format!(
                "Toshy is not running, but {} will start it at next login",
                names.join(", ")
            ),
            disable(&enabled),
        );
    }
    Finding::pass(NAME, "Toshy is not running")
}

#[cfg(test)]
mod tests;
