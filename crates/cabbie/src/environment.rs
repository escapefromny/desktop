//! What `cabbie serve` tells the engine about the machine: the desktop,
//! distro and desktop version `when` clauses test (keys.md, Focus and
//! context).
//!
//! [`detect`] composes `cabbie_core::env`'s pure functions over three
//! injected readers; [`Readers::real`] is the thin edge that reads the
//! process environment, `/etc` and `gnome-shell --version`.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use cabbie_core::env::{Environment, desktop_from_env, desktop_version, distro_from_release};

/// Where the distro is read from, in order.
pub const OS_RELEASE: &str = "/etc/os-release";
pub const LSB_RELEASE: &str = "/etc/lsb-release";

/// How long `gnome-shell --version` may take before startup goes on
/// without a desktop version.
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(2);

/// How [`detect`] reads the machine. Each reader returns `None` for
/// anything missing, unreadable or failed.
pub struct Readers<'a> {
    /// One environment variable of the process.
    pub var: &'a dyn Fn(&str) -> Option<String>,
    /// A whole text file.
    pub file: &'a dyn Fn(&Path) -> Option<String>,
    /// What a command printed on stdout, when it ran and succeeded.
    pub run: &'a dyn Fn(&str, &[&str]) -> Option<String>,
}

impl std::fmt::Debug for Readers<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Readers").finish_non_exhaustive()
    }
}

impl Readers<'static> {
    /// This process's environment, the real files, and commands bounded by
    /// [`COMMAND_TIMEOUT`].
    pub fn real() -> Readers<'static> {
        Readers {
            var: &|name| std::env::var(name).ok(),
            file: &|path| std::fs::read_to_string(path).ok(),
            run: &|program, args| command_stdout(program, args, COMMAND_TIMEOUT),
        }
    }
}

/// The environment as `readers` find it. `gnome-shell --version` is run
/// only when the desktop is `gnome`; `KDE_SESSION_VERSION` is read only
/// for `kde`.
pub fn detect(readers: &Readers<'_>) -> Environment {
    let desktop = desktop_from_env(readers.var);
    let os_release = (readers.file)(Path::new(OS_RELEASE));
    let lsb_release = (readers.file)(Path::new(LSB_RELEASE));
    let distro = distro_from_release(os_release.as_deref(), lsb_release.as_deref());
    let gnome = match desktop.as_str() {
        "gnome" => (readers.run)("gnome-shell", &["--version"]),
        _ => None,
    };
    let kde = match desktop.as_str() {
        "kde" => (readers.var)("KDE_SESSION_VERSION"),
        _ => None,
    };
    let desktop_version = desktop_version(&desktop, gnome.as_deref(), kde.as_deref());
    Environment {
        desktop,
        distro,
        desktop_version,
    }
}

/// The environment on one line, for the log; blanks show as `unknown`.
pub fn describe(env: &Environment) -> String {
    let name = |s: &str| {
        if s.is_empty() {
            "unknown".to_owned()
        } else {
            s.to_owned()
        }
    };
    let version = env
        .desktop_version
        .map_or_else(|| "unknown".to_owned(), |v| v.to_string());
    format!(
        "desktop {}, distro {}, desktop_version {version}",
        name(&env.desktop),
        name(&env.distro)
    )
}

/// What `program args` printed on stdout, if it started, exited 0 within
/// `timeout` and printed valid UTF-8. A command still running at the
/// deadline is killed; one whose output stays open past it (a child it
/// left behind) is given up on. Never blocks much longer than `timeout`.
pub fn command_stdout(program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    let deadline = Instant::now() + timeout;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    // Ends when the pipe closes; if a straggler holds it open, the thread
    // outlives the wait but nothing waits on it.
    let _reader = thread::Builder::new()
        .name("cabbie-command".into())
        .spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = tx.send(bytes);
        })
        .ok()?;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    if !status.success() {
        return None;
    }
    // A moment more for the reader to see the pipe close, even at the
    // deadline.
    let left = deadline.saturating_duration_since(Instant::now());
    let bytes = rx.recv_timeout(left.max(READ_GRACE)).ok()?;
    String::from_utf8(bytes).ok()
}

/// How long [`command_stdout`] waits for the output of a command that has
/// exited, beyond the deadline.
const READ_GRACE: Duration = Duration::from_millis(100);

#[cfg(test)]
mod tests;
