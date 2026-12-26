//! Running a device test the way `cabbie serve` runs: in a process of its
//! own, with stderr not captured, and held locked by the daemon's thread
//! for its whole run.
//!
//! An in-process test cannot see a device thread that blocks on stderr:
//! libtest captures the output of each test thread, and of every thread it
//! spawns, into a buffer, so their writes never reach the process's stderr
//! or its lock. 0.1.0's `main` held stderr locked for the whole life of
//! `cabbie serve`, so on labpc a reader whose grabbed device went away
//! blocked for good in evdev's "Failed to ungrab device" message, and the
//! daemon waiting for that reader with it (B1 and B2 in the cabbie-0.1.1
//! plan). Holding the lock here makes any write to stderr from a thread
//! cabbie starts hang the child, which the parent then reports with every
//! thread's kernel wait channel and every open fd, as captured on labpc.
//!
//! The child is this test binary again, running only the one test with
//! `--nocapture` and [`CHILD`] set. It reports on stdout, which nothing
//! holds: its log lines, its panics, and the [`say`]s the parent waits for.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use log::{LevelFilter, Log, Metadata, Record};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;

/// Set in the child process.
pub const CHILD: &str = "CABBIE_DEVICE_TEST_CHILD";

/// Whether this process is a child.
pub fn is_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

/// Writes `line` to stdout, for the parent.
pub fn say(line: &str) {
    let _ = writeln!(io::stdout(), "{line}");
}

/// Every log line, as `cabbie serve`'s log would show it (without the
/// level and target).
static LOGGED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Logs to [`LOGGED`] and to stdout, never to stderr.
struct ChildLogger;

impl Log for ChildLogger {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        let line = record.args().to_string();
        say(&format!(
            "log: {} {}: {line}",
            record.level(),
            record.target()
        ));
        LOGGED.lock().unwrap().push(line);
    }

    fn flush(&self) {}
}

/// Sets the child up: its log and its panics go to stdout, since stderr
/// is held.
pub fn setup() {
    log::set_logger(&ChildLogger).expect("the child sets the only logger");
    log::set_max_level(LevelFilter::Debug);
    std::panic::set_hook(Box::new(|info| say(&format!("panic: {info}"))));
}

/// Whether `line` was logged.
pub fn logged(line: &str) -> bool {
    LOGGED.lock().unwrap().iter().any(|l| l == line)
}

/// A child, from the parent's side. Killed on drop.
pub struct Child {
    child: std::process::Child,
    lines: Receiver<String>,
    transcript: Arc<Mutex<String>>,
    /// The threads copying its stdout and stderr into `transcript`. Each
    /// ends at EOF, once the child has exited: it starts no process of its
    /// own that could hold the pipes open.
    copiers: Vec<thread::JoinHandle<()>>,
}

impl Child {
    /// Runs `test` (its full path in this target) in a child.
    pub fn spawn(test: &str) -> Child {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([test, "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let transcript = Arc::new(Mutex::new(String::new()));
        let (tx, lines) = mpsc::channel();
        let (out, t) = (child.stdout.take().unwrap(), transcript.clone());
        let stdout = thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                t.lock().unwrap().push_str(&format!("{line}\n"));
                let _ = tx.send(line);
            }
        });
        let (mut err, t) = (child.stderr.take().unwrap(), transcript.clone());
        let stderr = thread::spawn(move || {
            let mut text = String::new();
            let _ = err.read_to_string(&mut text);
            t.lock().unwrap().push_str(&format!("[stderr]\n{text}"));
        });
        Child {
            child,
            lines,
            transcript,
            copiers: vec![stdout, stderr],
        }
    }

    /// Waits until the child [`say`]s `want`.
    pub fn wait_line(&mut self, want: &str, within: Duration) {
        let deadline = Instant::now() + within;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) if line == want => return,
                Ok(_) => {}
                Err(_) => self.fail(&format!("the child never said {want:?} in {within:?}")),
            }
        }
    }

    /// Sends the child SIGTERM.
    pub fn terminate(&self) {
        let pid = Pid::from_raw(self.child.id() as i32);
        kill(pid, Signal::SIGTERM).unwrap();
    }

    /// Waits for the child to exit, at most `within`, and returns how.
    pub fn wait_exit(&mut self, within: Duration) -> ExitStatus {
        let deadline = Instant::now() + within;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            if Instant::now() > deadline {
                self.fail(&format!("the child did not exit in {within:?}"));
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits for the child to exit and checks that its test passed.
    pub fn passes(&mut self, within: Duration) {
        let status = self.wait_exit(within);
        self.copied();
        let transcript = self.transcript.lock().unwrap().clone();
        assert!(
            status.success() && transcript.contains("1 passed"),
            "the child failed ({status}):\n{transcript}"
        );
    }

    /// What the child said so far.
    pub fn transcript(&self) -> String {
        self.transcript.lock().unwrap().clone()
    }

    /// Waits until everything the exited child wrote is in the transcript.
    fn copied(&mut self) {
        for copier in self.copiers.drain(..) {
            let _ = copier.join();
        }
    }

    /// Panics with what the child is waiting on, then kills it.
    fn fail(&mut self, why: &str) -> ! {
        let state = threads_and_fds(self.child.id());
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.copied();
        panic!("{why}\n{state}\ntranscript:\n{}", self.transcript());
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Every thread of `pid` (`comm`, `wchan`) and its open fds, as the labpc
/// evidence shows them.
fn threads_and_fds(pid: u32) -> String {
    let read = |p: String| std::fs::read_to_string(p).unwrap_or_default();
    let mut out = String::from("threads (comm wchan):\n");
    let dir = format!("/proc/{pid}/task");
    let mut tasks: Vec<_> = std::fs::read_dir(&dir)
        .map(|d| d.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    tasks.sort();
    for t in tasks {
        let t = t.display();
        let comm = read(format!("{t}/comm"));
        let wchan = read(format!("{t}/wchan"));
        out.push_str(&format!("  {} {wchan}\n", comm.trim()));
    }
    out.push_str("fds:\n");
    for (fd, target) in fds(&pid.to_string()) {
        out.push_str(&format!("  {fd} -> {target}\n"));
    }
    out
}

/// The open fds of process `pid` (`self` for this one) and what each
/// points to, in order.
fn fds(pid: &str) -> Vec<(u32, String)> {
    let mut fds: Vec<(u32, String)> = std::fs::read_dir(format!("/proc/{pid}/fd"))
        .map(|d| d.filter_map(Result::ok).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .map(|e| {
            let fd = e.file_name().to_string_lossy().parse().unwrap_or(0);
            let target = std::fs::read_link(e.path()).unwrap_or_default();
            (fd, target.display().to_string())
        })
        .collect();
    fds.sort();
    fds
}

/// Whether this process still has `/dev/input/<event>` open after the node
/// was removed: a device thread that never ended (B1 left two such fds on
/// labpc).
pub fn holds_removed(event: &str) -> bool {
    let dead = format!("/dev/input/{event} (deleted)");
    fds("self").iter().any(|(_, t)| *t == dead)
}
