//! Harness for the integration tests: a nested headless gnome-shell with
//! private buses (nested.sh), apps launched into it in their own process
//! groups, the test probe extension (what Mutter knows about each window)
//! and gdbus calls on the nested bus. Nothing here touches the owner's
//! session (rule R3): every process gets `env -i` plus the nested
//! environment, and every process is bounded by `timeout`.
//!
//! Scratch: `$EFNY_GTK4_MENUS_SCRATCH`, else Cargo's target tmp dir; each
//! session lives in `<scratch>/gm-<name>` and is deleted after a passing
//! test (kept after a failing one, for its logs).
#![allow(dead_code)]

pub mod files;
pub mod fixture;
mod session;
pub mod yelp;

pub use session::Session;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long any one child process may live (process-tree bound: the
/// children are killed by their own `timeout` even if the test dies).
pub(crate) const CHILD_LIMIT_S: &str = "300";

pub fn support_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support")
}

/// The module under test: `$EFNY_GTK4_MENUS_SO` (an absolute path; how
/// the release build, which the installer ships, is tested from a debug
/// test binary), else the cdylib `cargo build -p gtk4-menus` puts in
/// `<target>/<profile>/` (next to Cargo's target tmp dir; test binaries
/// live elsewhere in the build dir). The module logs its build profile
/// in its `loaded` line.
pub fn module_so() -> PathBuf {
    if let Some(p) = std::env::var_os("EFNY_GTK4_MENUS_SO") {
        let so = PathBuf::from(p);
        assert!(
            so.is_absolute() && so.is_file(),
            "EFNY_GTK4_MENUS_SO={}: not an absolute path to a file",
            so.display()
        );
        return so;
    }
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let target = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .parent()
        .expect("target dir");
    let so = target.join(profile).join("libefnygtk4menus.so");
    assert!(
        so.exists(),
        "{} missing: run `cargo build -p gtk4-menus` first or set EFNY_GTK4_MENUS_SO",
        so.display()
    );
    so
}

pub fn scratch() -> PathBuf {
    std::env::var_os("EFNY_GTK4_MENUS_SCRATCH")
        .map_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")), PathBuf::from)
}

/// Polls `f` every 50 ms until it returns Some or `secs` pass.
pub fn wait_for<T>(secs: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Some(v) = f() {
            return Some(v);
        }
        if Instant::now() > end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn running(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
        s.rsplit_once(") ")
            .is_some_and(|(_, r)| !r.starts_with('Z'))
    })
}

pub(crate) fn parent_of(pid: u32) -> Option<u32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(") ")?.1.split(' ').nth(1)?.parse().ok()
}

/// Live pids of process group `group`.
pub fn processes_in_group(group: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let stat = std::fs::read_to_string(e.path().join("stat")).unwrap_or_default();
        // After "(comm) ": state ppid pgrp ...
        let fields: Vec<&str> = stat
            .rsplit_once(") ")
            .map_or(Vec::new(), |(_, r)| r.split(' ').collect());
        if fields.len() > 2 && fields[0] != "Z" && fields[2] == group.to_string() {
            out.push(pid);
        }
    }
    out
}

/// Pids of processes whose environment has `XDG_RUNTIME_DIR=<run>`.
pub fn processes_with_runtime_dir(run: &Path) -> Vec<u32> {
    let needle = format!("XDG_RUNTIME_DIR={}", run.display());
    let mut out = Vec::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if std::fs::read(e.path().join("environ"))
            .is_ok_and(|env| env.split(|b| *b == 0).any(|kv| kv == needle.as_bytes()))
            && running(pid)
        {
            out.push(pid);
        }
    }
    out
}

/// A window as the probe reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win {
    pub pid: u32,
    pub menubar: String,
    pub app_id: String,
    pub size: (u32, u32),
    pub title: String,
}

/// `(['pid|menubar|app id|w|h|title', ...],)` or `(@as [],)`.
pub fn parse_windows(out: &str) -> Vec<Win> {
    let Some(inner) = out
        .split_once('[')
        .and_then(|(_, r)| r.rsplit_once(']'))
        .map(|(l, _)| l.trim())
    else {
        return Vec::new();
    };
    if inner.is_empty() {
        return Vec::new();
    }
    let inner = inner.trim_start_matches('\'').trim_end_matches('\'');
    inner
        .split("', '")
        .filter_map(|w| {
            let f: Vec<&str> = w.splitn(6, '|').collect();
            (f.len() == 6).then(|| Win {
                pid: f[0].parse().unwrap_or(0),
                menubar: f[1].into(),
                app_id: f[2].into(),
                size: (f[3].parse().unwrap_or(0), f[4].parse().unwrap_or(0)),
                title: f[5].into(),
            })
        })
        .collect()
}

#[derive(Debug)]
pub struct App {
    pub pid: u32,
    pub log: PathBuf,
    pub module_log: PathBuf,
    /// The `timeout` wrapper, reaped on close.
    pub child: std::cell::RefCell<std::process::Child>,
}

impl App {
    pub fn alive(&self) -> bool {
        self.child
            .borrow_mut()
            .try_wait()
            .is_ok_and(|s| s.is_none())
    }

    pub fn output(&self) -> String {
        read(&self.log)
    }

    pub fn module(&self) -> String {
        read(&self.module_log)
    }

    /// Waits until the app's output has `needle`.
    pub fn wait_output(&self, needle: &str, secs: u64) -> bool {
        wait_for(secs, || self.output().contains(needle).then_some(())).is_some()
    }

    /// Waits until the module log has `needle`.
    pub fn wait_module(&self, needle: &str, secs: u64) -> bool {
        wait_for(secs, || self.module().contains(needle).then_some(())).is_some()
    }

    /// TERM to the process group, KILL after 3 s; reaps it and asserts it
    /// is gone.
    pub fn close(&self) {
        for (sig, grace) in [("-TERM", 3), ("-KILL", 2)] {
            let _ = Command::new("kill")
                .args([sig, &format!("-{}", self.pid)])
                .stderr(Stdio::null())
                .status();
            let gone = wait_for(grace, || {
                self.child
                    .borrow_mut()
                    .try_wait()
                    .ok()
                    .flatten()
                    .map(|_| ())
            });
            if gone.is_some() {
                break;
            }
        }
        assert!(!self.alive(), "pid {} would not die", self.pid);
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if self.alive() {
            self.close();
        }
    }
}

#[test]
fn probe_output_parses() {
    assert_eq!(parse_windows("(@as [],)\n"), Vec::new());
    let w = parse_windows("(['12|/a/menus/menubar|org.x|600|400|T|x', '13||org.y|1|2|'],)\n");
    assert_eq!(w.len(), 2);
    assert_eq!(
        w[0],
        Win {
            pid: 12,
            menubar: "/a/menus/menubar".into(),
            app_id: "org.x".into(),
            size: (600, 400),
            title: "T|x".into()
        }
    );
    assert_eq!(w[1].menubar, "");
}
