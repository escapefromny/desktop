//! /var/crash before and after: a crash of anything the harness starts makes
//! apport write a report there and pop a dialog on the owner's desktop, even
//! headless. New or rewritten reports are reported with their ProcCmdline,
//! never deleted.

use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;

const DIR: &str = "/var/crash";

#[derive(Clone, Debug, Default)]
pub struct CrashWatch {
    before: BTreeMap<String, (u64, i64)>,
}

fn listing() -> BTreeMap<String, (u64, i64)> {
    let mut out = BTreeMap::new();
    if let Ok(dir) = std::fs::read_dir(DIR) {
        for e in dir.flatten() {
            if let Ok(m) = e.metadata() {
                out.insert(
                    e.file_name().to_string_lossy().into_owned(),
                    (m.size(), m.mtime()),
                );
            }
        }
    }
    out
}

/// The `Key: value` header of a report, if readable.
fn field(name: &str, key: &str) -> Option<String> {
    let text = std::fs::read(format!("{DIR}/{name}")).ok()?;
    let text = String::from_utf8_lossy(&text[..text.len().min(64 * 1024)]).into_owned();
    text.lines()
        .find_map(|l| l.strip_prefix(&format!("{key}: ")).map(str::to_string))
}

impl CrashWatch {
    pub fn start() -> Self {
        CrashWatch { before: listing() }
    }

    /// Reports that are new or changed since `start`, as readable lines.
    pub fn new_reports(&self) -> Vec<String> {
        listing()
            .into_iter()
            .filter(|(name, meta)| self.before.get(name) != Some(meta))
            .map(|(name, _)| {
                let cmd = field(&name, "ProcCmdline").unwrap_or_else(|| "(unreadable)".into());
                let date = field(&name, "Date").unwrap_or_default();
                format!("{DIR}/{name}: ProcCmdline: {cmd}; Date: {date}")
            })
            .collect()
    }
}
