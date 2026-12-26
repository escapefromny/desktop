//! Spawning children safely, and finding them again in /proc.
//!
//! Every child gets an empty environment plus an explicit list
//! (`env_clear`), no core dumps (`RLIMIT_CORE` 0, set in `pre_exec`), and
//! SIGKILL when the thread that spawned it exits (`PR_SET_PDEATHSIG`), and
//! joins the harness's process group.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

/// Spawns `argv` with exactly `env`, output to `log`, in process group
/// `pgid` (0 = a new group led by the child).
pub fn spawn(argv: &[&str], env: &[(String, String)], pgid: i32, log: &Path) -> io::Result<Child> {
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?;
    let err = out.try_clone()?;
    let mut cmd = Command::new(argv[0]);
    cmd.args(&argv[1..])
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .process_group(pgid);
    // SAFETY: only async-signal-safe calls (setrlimit, prctl) between fork
    // and exec.
    unsafe {
        cmd.pre_exec(|| {
            let none = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::setrlimit(libc::RLIMIT_CORE, &none) != 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::prctl(
                libc::PR_SET_PDEATHSIG,
                libc::SIGKILL as libc::c_ulong,
                0,
                0,
                0,
            ) != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    cmd.spawn()
}

/// Runs a short-lived helper (`ss`) scrubbed, and returns its stdout.
pub fn output(argv: &[&str]) -> io::Result<String> {
    let out = Command::new(argv[0])
        .args(&argv[1..])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::null())
        .output()?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: i32,
    pub pgid: i32,
    pub state: char,
    pub cmd: String,
}

/// This user's processes, zombies excluded.
pub fn scan() -> Vec<Proc> {
    let uid = unsafe { libc::getuid() };
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return out;
    };
    for e in dir.flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else {
            continue;
        };
        if e.metadata().map(|m| m.uid()).ok() != Some(uid) {
            continue;
        }
        let Ok(stat) = std::fs::read_to_string(e.path().join("stat")) else {
            continue;
        };
        // "pid (comm) state ppid pgrp ..."; comm may hold spaces and parens.
        let Some(close) = stat.rfind(')') else {
            continue;
        };
        let rest: Vec<&str> = stat[close + 1..].split_whitespace().collect();
        let (Some(state), Some(pgid)) = (rest.first(), rest.get(2)) else {
            continue;
        };
        let state = state.chars().next().unwrap_or('?');
        if state == 'Z' || state == 'X' {
            continue;
        }
        let cmd = std::fs::read(e.path().join("cmdline"))
            .map(|b| {
                String::from_utf8_lossy(&b)
                    .replace('\0', " ")
                    .trim()
                    .to_string()
            })
            .unwrap_or_default();
        out.push(Proc {
            pid,
            pgid: pgid.parse().unwrap_or(-1),
            state,
            cmd,
        });
    }
    out
}

/// Live members of process group `pgid`.
pub fn group(pgid: i32) -> Vec<Proc> {
    if pgid <= 0 {
        return Vec::new();
    }
    scan().into_iter().filter(|p| p.pgid == pgid).collect()
}

/// The environment of `pid` as `KEY=value` entries.
pub fn environ(pid: i32) -> Vec<String> {
    std::fs::read(format!("/proc/{pid}/environ"))
        .map(|b| {
            b.split(|c| *c == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Live processes (not this one) whose environment holds `marker`.
pub fn marked(marker: &str) -> Vec<Proc> {
    let me = std::process::id() as i32;
    scan()
        .into_iter()
        .filter(|p| p.pid != me && environ(p.pid).iter().any(|e| e == marker))
        .collect()
}

pub fn kill(pid: i32, sig: i32) {
    // SAFETY: plain syscall; a stale pid only gets ESRCH.
    unsafe {
        libc::kill(pid, sig);
    }
}

/// Signals process group `pgid`. Refuses anything that is not a real,
/// foreign group: `kill(-1)` would hit every process of the user, and our
/// own group holds the test runner.
pub fn kill_group(pgid: i32, sig: i32) {
    let own = unsafe { libc::getpgrp() };
    if pgid <= 1 || pgid == own {
        eprintln!("[harness] refusing to signal process group {pgid}");
        return;
    }
    // SAFETY: plain syscall on a group we created.
    unsafe {
        libc::kill(-pgid, sig);
    }
}
