//! The real [`System`]: reads files and `/proc`, runs a fixed set of
//! read-only query commands, and asks the running cabbie for its
//! `Status()` on the session bus.

use std::fs;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use cabbie_dbus::status::Dict;
use nix::unistd::{AccessFlags, access};

use super::system::{Loaded, Output, Process, Stat, System};

/// How long one query may take before it is killed.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The machine doctor runs on.
#[derive(Debug, Default)]
pub struct Real;

/// Whether `program args` is one of the read-only queries doctor makes.
/// Anything else is refused, so a mistake in a check cannot change the
/// system.
pub fn is_read_only(program: &str, args: &[&str]) -> bool {
    match (program, args) {
        ("gsettings", ["get", _, _]) => true,
        ("gnome-extensions", ["info", _]) => true,
        ("gnome-extensions", ["list", flags @ ..]) => flags.iter().all(|f| f.starts_with("--")),
        ("systemctl", args) => {
            let args = args.strip_prefix(&["--user"]).unwrap_or(args);
            matches!(
                args.first(),
                Some(&("show" | "is-enabled" | "is-active" | "list-units" | "list-unit-files"))
            )
        }
        _ => false,
    }
}

fn read_pipe(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// Waits for `child` up to `timeout`, killing it after that.
fn wait(child: &mut Child, timeout: Duration) -> Result<Option<i32>, String> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.code()),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("timed out after {}s", timeout.as_secs_f32()));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn process(dir: &Path, pid: u32) -> Option<Process> {
    let comm = fs::read_to_string(dir.join("comm")).ok()?;
    let cmdline = fs::read(dir.join("cmdline")).unwrap_or_default();
    Some(Process {
        pid,
        comm: comm.trim_end_matches('\n').to_owned(),
        cmdline: cmdline
            .split(|b| *b == 0)
            .filter(|a| !a.is_empty())
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect(),
    })
}

impl System for Real {
    fn read_file(&self, path: &Path) -> io::Result<String> {
        fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    fn list_dir(&self, path: &Path) -> io::Result<Vec<String>> {
        fs::read_dir(path)?
            .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect()
    }

    fn stat(&self, path: &Path) -> io::Result<Stat> {
        let m = fs::metadata(path)?;
        Ok(Stat {
            uid: m.uid(),
            gid: m.gid(),
            mode: m.mode() & 0o7777,
        })
    }

    fn access(&self, path: &Path, write: bool) -> bool {
        let mut mode = AccessFlags::R_OK;
        if write {
            mode |= AccessFlags::W_OK;
        }
        access(path, mode).is_ok()
    }

    fn processes(&self) -> io::Result<Vec<Process>> {
        let mut out = Vec::new();
        for entry in fs::read_dir("/proc")? {
            let entry = entry?;
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
                continue;
            };
            // A process may exit between listing and reading; skip it.
            out.extend(process(&entry.path(), pid));
        }
        Ok(out)
    }

    fn run(&self, program: &str, args: &[&str]) -> Result<Output, String> {
        if !is_read_only(program, args) {
            return Err(format!(
                "refused to run `{program} {}`: not a read-only query",
                args.join(" ")
            ));
        }
        let mut child = Command::new(program)
            .args(args)
            // Untranslated messages, so checks can recognise them.
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run `{program}`: {e}"))?;
        let stdout = read_pipe(child.stdout.take());
        let stderr = read_pipe(child.stderr.take());
        let code = wait(&mut child, TIMEOUT)?;
        Ok(Output {
            code,
            stdout: stdout.join().unwrap_or_default(),
            stderr: stderr.join().unwrap_or_default(),
        })
    }

    fn load_tree(&self, root: &Path) -> Result<Loaded, String> {
        match cabbie_config::load(&[root]) {
            Ok(config) => Ok(Loaded {
                keymaps: config.keymaps().len(),
                modmaps: config.modmaps().len(),
            }),
            Err(errors) => Err(match (errors.len(), errors.iter().next()) {
                (1, Some(first)) => format!("1 error: {first}"),
                (n, Some(first)) => format!("{n} errors, first {first}"),
                (n, None) => format!("{n} errors"),
            }),
        }
    }

    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn home(&self) -> Option<PathBuf> {
        std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from)
    }

    fn daemon_status(&self) -> Result<Option<Dict>, String> {
        crate::context::status_dict(&crate::session::Bus::Session)
    }

    fn prompt(&self, question: &str) -> Option<String> {
        let stdin = io::stdin();
        if !stdin.is_terminal() {
            return None;
        }
        let mut err = io::stderr();
        let _ = err.write_all(question.as_bytes());
        let _ = err.flush();
        let mut line = String::new();
        stdin.lock().read_line(&mut line).ok()?;
        Some(line)
    }
}

#[cfg(test)]
mod tests;
