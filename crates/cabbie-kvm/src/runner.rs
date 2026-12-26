//! The watcher's state machine, driven by the thread in `watcher.rs` and
//! directly by tests.
//!
//! Each rescan tick lists the proc filesystem. While a log is followed, the
//! tick only checks that its server process still runs and polls the log.
//! Otherwise it decides:
//!
//! - no server process: screen focus is restored and stays on (a client
//!   reports [`WatchEvent::Client`]);
//! - a server process: the freshest candidate log is attached, the current
//!   state is taken from its tail, and new lines drive screen focus;
//! - a server whose logs are all unusable: [`WatchEvent::Failed`], once,
//!   with focus on, retried on later ticks.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use jiff::Timestamp;
use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};

use crate::error::WatchError;
use crate::focus::{FocusSource, ScreenFocus};
use crate::follow::Follower;
use crate::line::{self, Transition};
use crate::procfs::{self, KvmProcess};
use crate::product::Role;
use crate::select::{self, Candidate};
use crate::watcher::{Msg, WatchEvent, WatcherConfig};

#[derive(Debug)]
struct Session {
    follower: Follower,
    pid: u32,
    candidate: Candidate,
    // Kept alive for as long as the log is followed.
    _inotify: RecommendedWatcher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Idle,
    Client,
    Following,
    Failed,
}

#[derive(Debug)]
pub(crate) struct Runner {
    config: WatcherConfig,
    focus: ScreenFocus,
    events: Sender<WatchEvent>,
    wake: Sender<Msg>,
    session: Option<Session>,
    mode: Mode,
}

impl Runner {
    pub(crate) fn new(
        config: WatcherConfig,
        focus: ScreenFocus,
        events: Sender<WatchEvent>,
        wake: Sender<Msg>,
    ) -> Self {
        Runner {
            config,
            focus,
            events,
            wake,
            session: None,
            mode: Mode::Idle,
        }
    }

    /// Rescans processes and follows, attaches or gives up as needed.
    pub(crate) fn tick(&mut self) {
        let procs = match procfs::scan(&self.config.proc_root) {
            Ok(procs) => procs,
            Err(e) => {
                let root = self.config.proc_root.clone();
                return self.fail(WatchError::ProcScan {
                    root,
                    error: e.to_string(),
                });
            }
        };
        if let Some(session) = &self.session {
            let alive = procs.iter().any(|p| {
                p.pid == session.pid
                    && p.product == session.candidate.product
                    && p.role != Some(Role::Client)
            });
            if alive {
                return self.poll();
            }
            self.detach();
        }
        self.evaluate(&procs);
    }

    /// Reads new lines of the followed log, if any.
    pub(crate) fn poll(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        match session.follower.poll() {
            Ok(lines) => lines.iter().for_each(|l| self.apply(l)),
            Err(e) => {
                let path = session.follower.path().to_path_buf();
                self.fail(WatchError::Follow {
                    path,
                    error: e.to_string(),
                });
            }
        }
    }

    /// Handles inotify activity in the followed log's directory.
    pub(crate) fn activity(&mut self, event: notify::Result<notify::Event>) {
        let Some(session) = &self.session else { return };
        match event {
            Ok(event) => {
                let name = session.follower.path().file_name();
                let ours =
                    event.paths.is_empty() || event.paths.iter().any(|p| p.file_name() == name);
                if ours {
                    self.poll();
                }
            }
            Err(e) => {
                let path = session.follower.path().to_path_buf();
                self.fail(WatchError::Inotify {
                    path,
                    error: e.to_string(),
                });
            }
        }
    }

    /// Stops following and restores focus, as at shutdown.
    pub(crate) fn shutdown(&mut self) {
        self.detach();
    }

    fn evaluate(&mut self, procs: &[KvmProcess]) {
        let possible: Vec<&KvmProcess> = procs
            .iter()
            .filter(|p| p.role != Some(Role::Client))
            .collect();
        let confirmed = possible.iter().any(|p| p.role == Some(Role::Server));
        if possible.is_empty() {
            return self.no_server(procs);
        }
        let candidates = self.candidates(&possible);
        let now = Timestamp::try_from(self.config.clock.now()).unwrap_or(Timestamp::UNIX_EPOCH);
        match select::choose(&candidates, now, &self.config.time_zone) {
            Ok(chosen) => self.attach(chosen),
            Err(rejected) if confirmed => self.fail(WatchError::NoUsableLog { rejected }),
            Err(_) => self.no_server(procs),
        }
    }

    fn candidates(&self, procs: &[&KvmProcess]) -> Vec<Candidate> {
        let mut out: Vec<Candidate> = Vec::new();
        for p in procs {
            let defaults = p.product.default_logs(&self.config.home, &self.config.root);
            for path in p.log_arg.iter().cloned().chain(defaults) {
                if out.iter().all(|c| c.path != path) {
                    out.push(Candidate {
                        path,
                        product: p.product,
                        pid: p.pid,
                        needs_server_line: p.role.is_none(),
                    });
                }
            }
        }
        out
    }

    fn no_server(&mut self, procs: &[KvmProcess]) {
        self.focus.restore(FocusSource::Watcher);
        match procs.iter().find(|p| p.role == Some(Role::Client)) {
            Some(client) => self.enter(
                Mode::Client,
                WatchEvent::Client {
                    product: client.product,
                },
            ),
            None => self.enter(Mode::Idle, WatchEvent::Idle),
        }
    }

    fn attach(&mut self, candidate: Candidate) {
        let path = candidate.path.clone();
        let (follower, tail) = match Follower::attach(&path) {
            Ok(attached) => attached,
            Err(e) => {
                return self.fail(WatchError::Follow {
                    path,
                    error: e.to_string(),
                });
            }
        };
        let inotify = match self.watch_dir(&path) {
            Ok(w) => w,
            Err(e) => {
                let dir = path.parent().unwrap_or(Path::new("/")).to_path_buf();
                return self.fail(WatchError::Inotify {
                    path: dir,
                    error: e.to_string(),
                });
            }
        };
        if current_state(&tail) == Some(Transition::Leave) {
            self.focus.set(false, FocusSource::Watcher);
        }
        let event = WatchEvent::Following {
            product: candidate.product,
            pid: candidate.pid,
            log: path,
        };
        self.session = Some(Session {
            follower,
            pid: candidate.pid,
            candidate,
            _inotify: inotify,
        });
        self.enter(Mode::Following, event);
        self.poll();
    }

    fn watch_dir(&self, path: &Path) -> notify::Result<RecommendedWatcher> {
        let wake = self.wake.clone();
        let mut w = notify::recommended_watcher(move |res| {
            // The thread is gone once nobody receives; nothing to do then.
            let _ = wake.send(Msg::Fs(res));
        })?;
        let dir: PathBuf = path.parent().unwrap_or(Path::new("/")).to_path_buf();
        w.watch(&dir, RecursiveMode::NonRecursive)?;
        Ok(w)
    }

    fn apply(&self, line: &str) {
        match line::transition(line) {
            Some(Transition::Leave) => self.focus.set(false, FocusSource::Watcher),
            Some(Transition::Enter) => self.focus.set(true, FocusSource::Watcher),
            None => false,
        };
    }

    fn detach(&mut self) {
        self.session = None;
        self.focus.restore(FocusSource::Watcher);
    }

    fn fail(&mut self, error: WatchError) {
        self.detach();
        self.enter(Mode::Failed, WatchEvent::Failed(error));
    }

    /// Switches mode, reporting `event` only when the mode changes, so a
    /// failure that persists across ticks is reported once.
    fn enter(&mut self, mode: Mode, event: WatchEvent) {
        if self.mode != mode || mode == Mode::Following {
            self.mode = mode;
            let _ = self.events.send(event);
        }
    }
}

/// The screen-focus state a log's tail shows for the current session: the
/// last leaving or entering line after the last `started server` line.
/// `None` when that part of the tail has neither, which means focused.
fn current_state(tail: &[String]) -> Option<Transition> {
    let start = tail
        .iter()
        .rposition(|l| line::started_server(l))
        .map_or(0, |i| i + 1);
    tail[start..].iter().rev().find_map(|l| line::transition(l))
}

#[cfg(test)]
#[path = "runner_failure_tests.rs"]
mod failure_tests;
#[cfg(test)]
#[path = "runner_harness.rs"]
mod harness;
#[cfg(test)]
#[path = "runner_tests.rs"]
mod tests;
