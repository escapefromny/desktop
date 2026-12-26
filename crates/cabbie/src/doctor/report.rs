//! Check results and how they are printed.

use std::io::Write;

/// How a check came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pass,
    /// Something to look at, which does not fail the run: a setting doctor
    /// reports but does not require, or state it could not read.
    Warn,
    Fail,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
        }
    }
}

/// The result of one check: a one-line reason and, unless it passed, the
/// fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub name: &'static str,
    pub status: Status,
    pub reason: String,
    pub fix: Option<String>,
}

impl Finding {
    pub fn pass(name: &'static str, reason: impl Into<String>) -> Self {
        Self::new(name, Status::Pass, reason.into(), None)
    }

    pub fn warn(name: &'static str, reason: impl Into<String>, fix: impl Into<String>) -> Self {
        Self::new(name, Status::Warn, reason.into(), Some(fix.into()))
    }

    pub fn fail(name: &'static str, reason: impl Into<String>, fix: impl Into<String>) -> Self {
        Self::new(name, Status::Fail, reason.into(), Some(fix.into()))
    }

    fn new(name: &'static str, status: Status, reason: String, fix: Option<String>) -> Self {
        Finding {
            name,
            status,
            reason,
            fix,
        }
    }
}

/// Prints one line per finding, its fix indented under it, then a count.
/// Write errors are ignored: the exit status is what matters.
pub fn render(findings: &[Finding], out: &mut impl Write) {
    let width = findings.iter().map(|f| f.name.len()).max().unwrap_or(0);
    for f in findings {
        let _ = writeln!(out, "{}  {:width$}  {}", f.status.label(), f.name, f.reason);
        if let Some(fix) = &f.fix {
            let _ = writeln!(out, "      {:width$}  fix: {fix}", "");
        }
    }
    let count = |s| findings.iter().filter(|f| f.status == s).count();
    let _ = writeln!(
        out,
        "{} passed, {} warnings, {} failed",
        count(Status::Pass),
        count(Status::Warn),
        count(Status::Fail)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_aligned_lines_fixes_and_counts() {
        let findings = [
            Finding::pass("udev rule", "ok"),
            Finding::warn("firefox", "not set", "set it"),
            Finding::fail("cabbie.service", "missing", "just install"),
        ];
        let mut out = Vec::new();
        render(&findings, &mut out);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "\
PASS  udev rule       ok
WARN  firefox         not set
                      fix: set it
FAIL  cabbie.service  missing
                      fix: just install
1 passed, 1 warnings, 1 failed
"
        );
    }

    #[test]
    fn renders_no_findings() {
        let mut out = Vec::new();
        render(&[], &mut out);
        assert_eq!(out, b"0 passed, 0 warnings, 0 failed\n");
    }

    #[test]
    fn constructors_set_status_and_fix() {
        assert_eq!(Finding::pass("a", "r").fix, None);
        assert_eq!(Finding::warn("a", "r", "f").status, Status::Warn);
        assert_eq!(Finding::fail("a", "r", "f").fix.as_deref(), Some("f"));
    }
}
