//! An in-memory [`System`] for the checks' unit tests.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use cabbie_dbus::status::Dict;
use cabbie_dbus::{EngineStatus, Status};

use super::system::{Loaded, Output, Process, Stat, System};

/// Fake machine state. Builders take `self` so a test reads as one
/// expression; anything not configured is absent.
#[derive(Debug, Default)]
pub struct Fake {
    files: BTreeMap<PathBuf, String>,
    dirs: BTreeSet<PathBuf>,
    unreadable: BTreeSet<PathBuf>,
    stats: BTreeMap<PathBuf, Stat>,
    /// Paths this process may read, and whether it may write them too.
    access: BTreeMap<PathBuf, bool>,
    processes: Option<Vec<Process>>,
    commands: BTreeMap<String, Result<Output, String>>,
    trees: BTreeMap<PathBuf, Result<Loaded, String>>,
    env: BTreeMap<String, String>,
    home: Option<PathBuf>,
    /// What `Status()` answers; no cabbie running when unset.
    daemon: Option<Result<Dict, String>>,
    answer: Option<String>,
    /// Every question asked through [`System::prompt`].
    pub asked: RefCell<Vec<String>>,
    /// Every command run, as `program arg...`.
    pub ran: RefCell<Vec<String>>,
}

/// A command result with this stdout and exit code 0.
pub fn ok(stdout: &str) -> Result<Output, String> {
    exit(0, stdout, "")
}

/// A command result with this exit code and output.
pub fn exit(code: i32, stdout: &str, stderr: &str) -> Result<Output, String> {
    Ok(Output {
        code: Some(code),
        stdout: stdout.into(),
        stderr: stderr.into(),
    })
}

impl Fake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn file(mut self, path: &str, text: &str) -> Self {
        self.files.insert(path.into(), text.into());
        self
    }

    pub fn dir(mut self, path: &str) -> Self {
        self.dirs.insert(path.into());
        self
    }

    /// Makes listing `path` fail with permission denied.
    pub fn unreadable(mut self, path: &str) -> Self {
        self.unreadable.insert(path.into());
        self
    }

    pub fn stat(mut self, path: &str, uid: u32, gid: u32, mode: u32) -> Self {
        self.stats.insert(path.into(), Stat { uid, gid, mode });
        self
    }

    /// Lets this process read `path`, and write it too when `write`.
    pub fn access(mut self, path: &str, write: bool) -> Self {
        self.access.insert(path.into(), write);
        self
    }

    pub fn process(mut self, pid: u32, comm: &str, cmdline: &[&str]) -> Self {
        self.processes.get_or_insert_with(Vec::new).push(Process {
            pid,
            comm: comm.into(),
            cmdline: cmdline.iter().map(|s| s.to_string()).collect(),
        });
        self
    }

    /// Makes the process list readable but empty.
    pub fn no_processes(mut self) -> Self {
        self.processes = Some(Vec::new());
        self
    }

    /// Sets the result of `command` (`program arg...`, space-joined).
    pub fn cmd(mut self, command: &str, result: Result<Output, String>) -> Self {
        self.commands.insert(command.into(), result);
        self
    }

    /// Sets what loading the config tree at `root` finds. A tree not set
    /// loads empty, as a missing root does.
    pub fn tree(mut self, root: &str, result: Result<Loaded, String>) -> Self {
        self.trees.insert(root.into(), result);
        self
    }

    pub fn env(mut self, name: &str, value: &str) -> Self {
        self.env.insert(name.into(), value.into());
        self
    }

    pub fn home(mut self, path: &str) -> Self {
        self.home = Some(path.into());
        self
    }

    /// A running cabbie that detected this desktop, distro and version.
    pub fn daemon(self, desktop: &str, distro: &str, version: Option<u32>) -> Self {
        let engine = EngineStatus {
            desktop: desktop.into(),
            distro: distro.into(),
            desktop_version: version,
            ..EngineStatus::default()
        };
        self.daemon_reply(Ok(Status::new(engine, None).to_dict()))
    }

    /// What the running cabbie's `Status()` call gives.
    pub fn daemon_reply(mut self, reply: Result<Dict, String>) -> Self {
        self.daemon = Some(reply);
        self
    }

    /// Makes [`System::prompt`] return `line`, as if typed at a terminal.
    pub fn answer(mut self, line: &str) -> Self {
        self.answer = Some(line.into());
        self
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.dirs.contains(path)
            || self
                .files
                .keys()
                .chain(self.stats.keys())
                .any(|f| f.starts_with(path) && f != path)
    }
}

fn not_found() -> io::Error {
    io::ErrorKind::NotFound.into()
}

impl System for Fake {
    fn read_file(&self, path: &Path) -> io::Result<String> {
        self.files.get(path).cloned().ok_or_else(not_found)
    }

    fn list_dir(&self, path: &Path) -> io::Result<Vec<String>> {
        if self.unreadable.contains(path) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if !self.is_dir(path) {
            return Err(not_found());
        }
        let names: BTreeSet<String> = self
            .files
            .keys()
            .chain(&self.dirs)
            .chain(self.stats.keys())
            .filter(|p| p.parent() == Some(path))
            .filter_map(|p| p.file_name()?.to_str().map(str::to_owned))
            .collect();
        Ok(names.into_iter().collect())
    }

    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.stats.get(path).copied().ok_or_else(not_found)
    }

    fn access(&self, path: &Path, write: bool) -> bool {
        self.access.get(path).is_some_and(|&w| w || !write)
    }

    fn processes(&self) -> io::Result<Vec<Process>> {
        self.processes
            .clone()
            .ok_or_else(|| io::Error::new(io::ErrorKind::PermissionDenied, "no /proc"))
    }

    fn run(&self, program: &str, args: &[&str]) -> Result<Output, String> {
        let line = std::iter::once(program)
            .chain(args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        self.ran.borrow_mut().push(line.clone());
        self.commands
            .get(&line)
            .cloned()
            .unwrap_or_else(|| Err(format!("{program}: not found")))
    }

    fn load_tree(&self, root: &Path) -> Result<Loaded, String> {
        self.trees.get(root).cloned().unwrap_or(Ok(Loaded {
            keymaps: 0,
            modmaps: 0,
        }))
    }

    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }

    fn home(&self) -> Option<PathBuf> {
        self.home.clone()
    }

    fn daemon_status(&self) -> Result<Option<Dict>, String> {
        match &self.daemon {
            None => Ok(None),
            Some(Ok(dict)) => Ok(Some(
                dict.iter()
                    .map(|(k, v)| (k.clone(), v.try_clone().expect("no fds")))
                    .collect(),
            )),
            Some(Err(e)) => Err(e.clone()),
        }
    }

    fn prompt(&self, question: &str) -> Option<String> {
        self.asked.borrow_mut().push(question.into());
        self.answer.clone()
    }
}
