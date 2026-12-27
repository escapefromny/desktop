//! Low-level system probes for [`crate::health`]: systemd unit queries and `/proc` lookup.

use std::fs;
use std::path::Path;
use std::process::Command;

pub(crate) fn systemd_unit_info(unit: &str) -> (String, Option<u32>) {
    let Ok(out) = Command::new("systemctl")
        .args(["--user", "show", unit, "--property=ActiveState,MainPID"])
        .output()
    else {
        return ("unavailable".into(), None);
    };
    parse_systemd_show(&String::from_utf8_lossy(&out.stdout))
}

pub(crate) fn parse_systemd_show(text: &str) -> (String, Option<u32>) {
    let mut state = "unknown".to_owned();
    let mut pid = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("ActiveState=") {
            state = v.trim().to_owned();
        } else if let Some(v) = line.strip_prefix("MainPID=") {
            pid = v.trim().parse::<u32>().ok().filter(|&p| p > 0);
        }
    }
    (state, pid)
}

pub(crate) fn find_process_pid(bin_path: &str, proc_name: &str) -> Option<u32> {
    let entries = fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let proc_dir = entry.path();
        if let Ok(exe) = fs::read_link(proc_dir.join("exe")) {
            let exe_str = exe.to_string_lossy();
            let clean = exe_str.strip_suffix(" (deleted)").unwrap_or(&exe_str);
            if clean == bin_path || exe.file_name().is_some_and(|n| n == proc_name) {
                return Some(pid);
            }
        }
        if let Ok(raw) = fs::read(proc_dir.join("cmdline")) {
            let first = raw.split(|&b| b == 0).next().unwrap_or(&[]);
            let arg0 = String::from_utf8_lossy(first);
            if arg0 == bin_path
                || Path::new(arg0.as_ref())
                    .file_name()
                    .is_some_and(|n| n == proc_name)
            {
                return Some(pid);
            }
        }
    }
    None
}
