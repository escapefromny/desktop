//! Headless GTK + AT-SPI harness (the recipe in the escapefromny repo's
//! docs/loops/menu-sources-r1/spikes/harness.md, in Rust). Used by
//! `snake probe-accels` and, through `#[path]`, by the headless tests
//! (`tests/atspi_support`). Nothing on the daemon's path starts one.
//!
//! A `Harness` owns a scratch dir `$S` (short, under `/tmp`) and one process
//! group holding: a private session bus and a private system bus (own
//! config, empty service dir, so nothing is bus-activated), optionally
//! `at-spi-bus-launcher` (private a11y bus + registry), optionally a
//! headless display (gnome-shell for GTK4, broadwayd for GTK3), and the apps.
//! Every child is spawned with `env_clear` and an explicit environment
//! pointing HOME, XDG_* and the runtime dir into `$S`, no core dumps,
//! PDEATHSIG, and the harness's process group. `/var/crash` is listed at
//! start and compared at shutdown.
//!
//! ```text
//! let Some(mut h) = Harness::start(Display::Shell) else { return };
//! let pid = h.spawn_app(&["/usr/bin/python3", "-I", FIXTURE], &[("FIXTURE_OUT", out)]);
//! let frame = h.wait_frame(pid);
//! ... h.session_address / h.a11y_address ...
//! h.shutdown().unwrap();                            // or just drop it
//! ```
//!
//! Teardown (`shutdown` or `Drop`): run the isolation check (a failure
//! makes `shutdown` fail, so every harness run checks it); TERM the
//! apps, then the group; KILL the
//! group after 3 s; sweep processes that left the group (ibus-daemon calls
//! setsid) by the marker `XDG_RUNTIME_DIR=$S/run` in their environment;
//! verify nothing is left; remove `$S`; report new `/var/crash` files.
//! PDEATHSIG fires when the *thread* that spawned a child exits, so create,
//! use and drop a Harness on one thread.

pub mod a11y;
pub mod crash;
pub mod isolation;
pub mod procs;
mod start;
mod teardown;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Child;
use std::time::Duration;

#[allow(unused_imports)] // the tests use what the probe does not
pub use start::{make_scratch, Display};

pub struct Harness {
    /// `$S`: every file, socket and runtime dir of the harness.
    pub dir: PathBuf,
    pub session_address: String,
    pub system_address: String,
    /// Empty without at-spi.
    pub a11y_address: String,
    pgid: i32,
    daemons: Vec<(String, Child)>,
    pub(crate) apps: Vec<Child>,
    display_env: Vec<(String, String)>,
    crash: crash::CrashWatch,
    down: bool,
}

impl Harness {
    /// `KEY=value` that every process we start carries and nothing of the
    /// desktop can: the sweep's marker.
    pub fn marker(&self) -> String {
        format!("XDG_RUNTIME_DIR={}", self.dir.join("run").display())
    }

    /// The environment every child gets (before display variables).
    pub fn base_env(&self) -> Vec<(String, String)> {
        let s = |p: &str| self.dir.join(p).display().to_string();
        let mut env: Vec<(String, String)> = [
            ("PATH", "/usr/bin:/bin".to_string()),
            ("LANG", "C.UTF-8".to_string()),
            ("HOME", s("home")),
            ("XDG_CONFIG_HOME", s("cfg")),
            ("XDG_DATA_HOME", s("data")),
            ("XDG_CACHE_HOME", s("cache")),
            ("XDG_RUNTIME_DIR", s("run")),
            ("GSETTINGS_BACKEND", "memory".to_string()),
            ("GIO_USE_VFS", "local".to_string()),
            ("GIO_USE_VOLUME_MONITOR", "unix".to_string()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        if !self.session_address.is_empty() {
            env.push((
                "DBUS_SESSION_BUS_ADDRESS".into(),
                self.session_address.clone(),
            ));
        }
        if !self.system_address.is_empty() {
            env.push((
                "DBUS_SYSTEM_BUS_ADDRESS".into(),
                self.system_address.clone(),
            ));
        }
        env
    }

    /// Starts a long-running helper in the group; it is stopped at teardown.
    pub fn spawn_daemon(&mut self, label: &str, argv: &[&str], extra: &[(&str, &str)]) -> u32 {
        let mut env = self.base_env();
        env.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let log = self.dir.join(format!("{label}.log"));
        let child = procs::spawn(argv, &env, self.pgid, &log)
            .unwrap_or_else(|e| panic!("spawning {argv:?}: {e}"));
        if self.pgid == 0 {
            self.pgid = child.id() as i32;
        }
        let pid = child.id();
        self.daemons.push((label.to_string(), child));
        pid
    }

    /// Stops one helper started with `spawn_daemon` (TERM, wait, KILL).
    pub fn stop_daemon(&mut self, label: &str) {
        if let Some(i) = self.daemons.iter().position(|(l, _)| l == label) {
            let (_, mut child) = self.daemons.remove(i);
            teardown::stop_child(&mut child, Duration::from_secs(3));
        }
    }

    /// Starts an app on the headless display; returns its pid.
    pub fn spawn_app(&mut self, argv: &[&str], extra: &[(&str, &str)]) -> u32 {
        self.try_spawn_app(argv, extra)
            .unwrap_or_else(|e| panic!("spawning {argv:?}: {e}"))
    }

    /// As `spawn_app`, with the spawn error returned.
    pub fn try_spawn_app(&mut self, argv: &[&str], extra: &[(&str, &str)]) -> std::io::Result<u32> {
        let mut env = self.base_env();
        env.extend(self.display_env.iter().cloned());
        env.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let n = self.apps.len();
        let log = self.dir.join(format!("app{n}.log"));
        let child = procs::spawn(argv, &env, self.pgid, &log)?;
        let pid = child.id();
        self.apps.push(child);
        Ok(pid)
    }

    /// Stops one app (TERM, then KILL after 3 s) and reaps it.
    pub fn stop_app(&mut self, pid: u32) {
        if let Some(i) = self.apps.iter().position(|c| c.id() == pid) {
            let mut child = self.apps.remove(i);
            teardown::stop_child(&mut child, Duration::from_secs(3));
        }
    }

    /// Waits (20 s) for the app's frame on the a11y bus; panics with the
    /// logs on timeout. Returns (bus name, frame path) and the time taken.
    pub fn wait_frame(&self, pid: u32) -> ((String, String), Duration) {
        self.try_wait_frame(pid, Duration::from_secs(20))
            .unwrap_or_else(|e| panic!("{e}"))
    }

    /// As `wait_frame`, with `limit`; the error holds the last state seen
    /// and the logs.
    pub fn try_wait_frame(
        &self,
        pid: u32,
        limit: Duration,
    ) -> Result<((String, String), Duration), String> {
        a11y::wait_frame(&self.a11y_address, pid, limit)
            .map_err(|last| format!("app {pid} never showed a frame ({last})\n{}", self.logs()))
    }

    /// A blocking connection to the private session bus.
    pub fn session(&self) -> zbus::blocking::Connection {
        a11y::connect(&self.session_address).expect("private session bus")
    }

    /// Every pid we can attribute to the harness: the group plus the marker.
    pub fn pids(&self) -> BTreeSet<i32> {
        let mut pids: BTreeSet<i32> = procs::group(self.pgid).iter().map(|p| p.pid).collect();
        pids.extend(procs::marked(&self.marker()).iter().map(|p| p.pid));
        pids
    }

    /// The isolation check from harness.md.
    pub fn check_isolation(&self) -> Result<String, String> {
        isolation::check(&self.pids(), &self.dir.display().to_string())
    }

    /// All logs in `$S`, for error messages.
    pub fn logs(&self) -> String {
        let mut out = String::new();
        if let Ok(dir) = std::fs::read_dir(&self.dir) {
            let mut names: Vec<_> = dir.flatten().map(|e| e.path()).collect();
            names.sort();
            for p in names
                .into_iter()
                .filter(|p| p.extension().is_some_and(|e| e == "log"))
            {
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                let tail: Vec<&str> = text.lines().rev().take(30).collect();
                out.push_str(&format!("==> {} <==\n", p.display()));
                for l in tail.into_iter().rev() {
                    out.push_str(l);
                    out.push('\n');
                }
            }
        }
        out
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    /// Tears everything down and says whether it was clean: no process
    /// left, `$S` removed, no new crash report.
    pub fn shutdown(mut self) -> Result<(), String> {
        let problems = teardown::run(&mut self);
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        if !self.down {
            for p in teardown::run(self) {
                eprintln!("[harness] {p}");
            }
        }
    }
}
