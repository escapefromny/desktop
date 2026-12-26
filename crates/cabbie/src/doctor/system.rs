//! The boundary between `cabbie doctor`'s checks and the machine.
//!
//! Every check reads the system only through [`System`], so each one is
//! unit-tested against fake state. Nothing here writes: the trait has no
//! method that could change a file, a unit or a setting.

use std::io;
use std::path::{Path, PathBuf};

use cabbie_dbus::status::Dict;

/// Ownership and permission bits of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    pub uid: u32,
    pub gid: u32,
    /// Permission bits only (`0o7777` mask).
    pub mode: u32,
}

/// A running process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    /// The kernel's short name (`/proc/<pid>/comm`, at most 15 bytes).
    pub comm: String,
    /// The command line, one entry per argument.
    pub cmdline: Vec<String>,
}

/// What a finished command printed and how it exited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The exit code, or `None` when the command was killed by a signal.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }
}

/// What loading a config tree found: how many keymap and modmap entries
/// it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loaded {
    pub keymaps: usize,
    pub modmaps: usize,
}

/// Read-only access to the machine `cabbie doctor` inspects.
pub trait System {
    /// Reads a whole file as text. Invalid UTF-8 is replaced, not an error.
    fn read_file(&self, path: &Path) -> io::Result<String>;

    /// Lists the entry names of a directory, in no particular order.
    fn list_dir(&self, path: &Path) -> io::Result<Vec<String>>;

    /// Ownership and permissions of a path, following symlinks.
    fn stat(&self, path: &Path) -> io::Result<Stat>;

    /// Whether this process may open `path` for reading, and for writing
    /// too when `write`, as access(2) answers: ACLs count, nothing is
    /// opened.
    fn access(&self, path: &Path, write: bool) -> bool;

    /// Every running process.
    fn processes(&self) -> io::Result<Vec<Process>>;

    /// Runs a read-only query command (`gsettings get`, `systemctl --user
    /// show`, `gnome-extensions list`). `Err` means it could not be run at
    /// all: not installed, refused, or timed out.
    fn run(&self, program: &str, args: &[&str]) -> Result<Output, String>;

    /// Loads the config tree at `root` on its own, as cabbie's config loader
    /// does. `Err` is its first error and how many there are.
    fn load_tree(&self, root: &Path) -> Result<Loaded, String>;

    /// An environment variable of the doctor process, if set.
    fn env(&self, name: &str) -> Option<String>;

    /// The user's home directory, if known.
    fn home(&self) -> Option<PathBuf>;

    /// The running cabbie's `Status()` reply on the session bus, undecoded
    /// (read-only). `Ok(None)` when no cabbie owns the name; `Err` when
    /// the bus or the reply cannot be read.
    fn daemon_status(&self) -> Result<Option<Dict>, String>;

    /// Shows `question` to the user and returns the line they typed, or
    /// `None` when there is no terminal to ask on.
    fn prompt(&self, question: &str) -> Option<String>;
}
