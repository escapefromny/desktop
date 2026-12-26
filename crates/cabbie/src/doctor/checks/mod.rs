//! The individual checks, one module per topic, and the helpers they share.

pub mod accounts;
pub mod desktop;
pub mod firefox;
pub mod gnome;
pub mod hid_apple;
pub mod ibus;
pub mod modules;
pub mod quirk;
pub mod shipped;
pub mod toshy;
pub mod udev;
pub mod unit;
pub mod xkb;

use std::path::Path;

use super::system::{Output, System};

/// Runs a query command and returns its stdout, or why it failed (see
/// [`failure`]).
pub fn query(sys: &dyn System, program: &str, args: &[&str]) -> Result<String, String> {
    let output = sys.run(program, args)?;
    if output.success() {
        Ok(output.stdout)
    } else {
        Err(failure(program, &output))
    }
}

/// Why a command failed: the first line of stderr, or the exit status when
/// stderr is empty.
pub fn failure(program: &str, output: &Output) -> String {
    let first = output.stderr.lines().map(str::trim).find(|l| !l.is_empty());
    match (first, output.code) {
        (Some(line), _) => line.to_owned(),
        (None, Some(code)) => format!("`{program}` exited with status {code}"),
        (None, None) => format!("`{program}` was killed by a signal"),
    }
}

/// `gsettings get <schema> <key>`, raw.
pub fn gsettings(sys: &dyn System, schema: &str, key: &str) -> Result<String, String> {
    query(sys, "gsettings", &["get", schema, key]).map(|s| s.trim().to_owned())
}

/// The names in `dir` ending in `suffix`, sorted; empty if `dir` is
/// unreadable.
pub fn names_with_suffix(sys: &dyn System, dir: &str, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = sys
        .list_dir(Path::new(dir))
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.ends_with(suffix))
        .collect();
    names.sort();
    names
}

/// Files of a systemd-style drop-in directory set (udev rules,
/// modules-load.d): every name ending in `suffix` across `dirs`, each
/// taken from the first dir that has it (earlier dirs override later
/// ones), sorted by name, which is the order they are applied in.
pub fn overlaid(sys: &dyn System, dirs: &[&str], suffix: &str) -> Vec<String> {
    let mut chosen: Vec<(String, String)> = Vec::new();
    for dir in dirs {
        for name in names_with_suffix(sys, dir, suffix) {
            if !chosen.iter().any(|(n, _)| *n == name) {
                chosen.push((name.clone(), format!("{dir}/{name}")));
            }
        }
    }
    chosen.sort();
    chosen.into_iter().map(|(_, path)| path).collect()
}

#[cfg(test)]
mod tests {
    use super::super::fake::{Fake, exit, ok};
    use super::*;

    #[test]
    fn query_returns_stdout_or_the_reason() {
        let sys = Fake::new()
            .cmd("a", ok("out\n"))
            .cmd("b", exit(1, "", "\n  first  \nsecond"))
            .cmd("c", exit(4, "", ""))
            .cmd(
                "d",
                Ok(Output {
                    code: None,
                    stdout: String::new(),
                    stderr: String::new(),
                }),
            );
        assert_eq!(query(&sys, "a", &[]), Ok("out\n".into()));
        assert_eq!(query(&sys, "b", &[]), Err("first".into()));
        assert_eq!(
            query(&sys, "c", &[]),
            Err("`c` exited with status 4".into())
        );
        assert_eq!(
            query(&sys, "d", &[]),
            Err("`d` was killed by a signal".into())
        );
        assert_eq!(query(&sys, "e", &[]), Err("e: not found".into()));
    }

    #[test]
    fn gsettings_trims() {
        let sys = Fake::new().cmd("gsettings get s k", ok("''\n"));
        assert_eq!(gsettings(&sys, "s", "k"), Ok("''".into()));
    }

    #[test]
    fn overlaid_prefers_earlier_dirs_and_sorts_by_name() {
        let sys = Fake::new()
            .file("/etc/r/70-b.rules", "")
            .file("/etc/r/README", "")
            .file("/usr/r/70-b.rules", "")
            .file("/usr/r/10-a.rules", "")
            .file("/usr/r/99-z.rules", "");
        assert_eq!(
            overlaid(&sys, &["/etc/r", "/missing", "/usr/r"], ".rules"),
            [
                "/usr/r/10-a.rules",
                "/etc/r/70-b.rules",
                "/usr/r/99-z.rules"
            ]
        );
        assert_eq!(
            overlaid(&sys, &["/missing"], ".rules"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn names_with_suffix_sorts_and_tolerates_missing_dirs() {
        let sys = Fake::new()
            .dir("/empty")
            .file("/d/b.conf", "")
            .file("/d/a.conf", "")
            .dir("/d/c.conf");
        assert_eq!(
            names_with_suffix(&sys, "/d", ".conf"),
            ["a.conf", "b.conf", "c.conf"]
        );
        assert_eq!(names_with_suffix(&sys, "/empty", ""), Vec::<String>::new());
        assert_eq!(
            names_with_suffix(&sys, "/missing", ""),
            Vec::<String>::new()
        );
    }
}
