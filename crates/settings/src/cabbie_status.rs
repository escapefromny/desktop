//! Non-blocking snapshot of `cabbie` installation, systemd user service, and `cabbie doctor`.

use std::path::Path;
use std::process::Command;

/// Expected installed binary path for `cabbie`.
pub const CABBIE_BIN: &str = "/usr/local/bin/cabbie";

/// Systemd user unit name for `cabbie`.
pub const CABBIE_SERVICE: &str = "cabbie.service";

/// Severity of a single `cabbie doctor` check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckLevel {
    Pass,
    Warn,
    Fail,
}

/// One parsed line from `cabbie doctor`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoctorCheck {
    pub level: CheckLevel,
    pub name: String,
    pub detail: String,
}

/// Point-in-time health snapshot for `cabbie`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabbieStatus {
    pub installed: bool,
    pub service_active: bool,
    /// Raw state from `systemctl --user is-active cabbie.service`.
    pub service_state: String,
    pub doctor_checks: Vec<DoctorCheck>,
    pub passed: usize,
    pub warnings: usize,
    pub failed: usize,
    /// Short summary text suitable for direct display in a status card.
    pub summary: String,
}

/// Synchronously probes `cabbie` installation, service status, and `cabbie doctor`.
pub fn snapshot() -> CabbieStatus {
    let installed = Path::new(CABBIE_BIN).is_file();
    let (service_active, service_state) = check_service();
    if !installed {
        return CabbieStatus {
            installed: false,
            service_active,
            service_state,
            doctor_checks: Vec::new(),
            passed: 0,
            warnings: 0,
            failed: 0,
            summary: format!("{CABBIE_BIN} is not installed"),
        };
    }

    match Command::new(CABBIE_BIN).arg("doctor").output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let parsed = parse_doctor_output(&text);
            CabbieStatus {
                installed: true,
                service_active,
                service_state,
                doctor_checks: parsed.checks,
                passed: parsed.passed,
                warnings: parsed.warnings,
                failed: parsed.failed,
                summary: parsed.summary,
            }
        }
        Err(err) => CabbieStatus {
            installed: true,
            service_active,
            service_state,
            doctor_checks: Vec::new(),
            passed: 0,
            warnings: 0,
            failed: 0,
            summary: format!("failed to run cabbie doctor: {err}"),
        },
    }
}

/// Spawns a background thread to collect [`CabbieStatus`] without blocking the UI thread.
pub fn snapshot_async() -> async_channel::Receiver<CabbieStatus> {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(snapshot());
    });
    rx
}

fn check_service() -> (bool, String) {
    match Command::new("systemctl")
        .args(["--user", "is-active", CABBIE_SERVICE])
        .output()
    {
        Ok(out) => {
            let state = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            let active = out.status.success() && state == "active";
            let label = if state.is_empty() {
                "unknown".to_owned()
            } else {
                state
            };
            (active, label)
        }
        Err(_) => (false, "unavailable".to_owned()),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedDoctor {
    checks: Vec<DoctorCheck>,
    passed: usize,
    warnings: usize,
    failed: usize,
    summary: String,
}

/// Parses `cabbie doctor` stdout lines (`PASS|WARN|FAIL  <name>  <reason>` + summary).
fn parse_doctor_output(output: &str) -> ParsedDoctor {
    let mut checks = Vec::new();
    let mut summary = String::new();

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("fix:") {
            continue;
        }
        if let Some((level, rest)) = strip_level(line) {
            let (name, detail) = split_name_detail(rest.trim());
            checks.push(DoctorCheck {
                level,
                name: name.to_owned(),
                detail: detail.to_owned(),
            });
        } else if trimmed.contains("passed") && trimmed.contains("failed") {
            summary = trimmed.to_owned();
        }
    }

    let passed = checks
        .iter()
        .filter(|c| c.level == CheckLevel::Pass)
        .count();
    let warnings = checks
        .iter()
        .filter(|c| c.level == CheckLevel::Warn)
        .count();
    let failed = checks
        .iter()
        .filter(|c| c.level == CheckLevel::Fail)
        .count();
    if summary.is_empty() {
        summary = format!("{passed} passed, {warnings} warnings, {failed} failed");
    }

    ParsedDoctor {
        checks,
        passed,
        warnings,
        failed,
        summary,
    }
}

fn strip_level(line: &str) -> Option<(CheckLevel, &str)> {
    if let Some(rest) = line.strip_prefix("PASS") {
        rest.starts_with(char::is_whitespace)
            .then_some((CheckLevel::Pass, rest))
    } else if let Some(rest) = line.strip_prefix("WARN") {
        rest.starts_with(char::is_whitespace)
            .then_some((CheckLevel::Warn, rest))
    } else if let Some(rest) = line.strip_prefix("FAIL") {
        rest.starts_with(char::is_whitespace)
            .then_some((CheckLevel::Fail, rest))
    } else {
        None
    }
}

fn split_name_detail(rest: &str) -> (&str, &str) {
    match rest.find("  ") {
        Some(idx) => (rest[..idx].trim(), rest[idx..].trim()),
        None => (rest.trim(), ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_cabbie_doctor_output() {
        let sample = "\
PASS  udev rule       ok
WARN  firefox         not set
                      fix: set it
FAIL  cabbie.service  missing
                      fix: just install
1 passed, 1 warnings, 1 failed
";
        let parsed = parse_doctor_output(sample);
        assert_eq!(parsed.passed, 1);
        assert_eq!(parsed.warnings, 1);
        assert_eq!(parsed.failed, 1);
        assert_eq!(parsed.summary, "1 passed, 1 warnings, 1 failed");
        assert_eq!(
            parsed.checks,
            vec![
                DoctorCheck {
                    level: CheckLevel::Pass,
                    name: "udev rule".into(),
                    detail: "ok".into(),
                },
                DoctorCheck {
                    level: CheckLevel::Warn,
                    name: "firefox".into(),
                    detail: "not set".into(),
                },
                DoctorCheck {
                    level: CheckLevel::Fail,
                    name: "cabbie.service".into(),
                    detail: "missing".into(),
                },
            ]
        );
    }

    #[test]
    fn synthesizes_summary_when_missing() {
        let parsed = parse_doctor_output("PASS  udev rule  ok\n");
        assert_eq!(parsed.passed, 1);
        assert_eq!(parsed.summary, "1 passed, 0 warnings, 0 failed");
    }
}
