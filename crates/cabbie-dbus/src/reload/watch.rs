//! Watching the config trees and reloading after a burst of changes.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use notify::event::{AccessKind, AccessMode};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use super::{Reload, Reloader};
use crate::service::Log;

/// How long the trees must stay quiet after a change before they are
/// reloaded, so an editor's save (write, rename, chmod) or a `git
/// checkout` reloads once.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(250);

/// A burst that never goes quiet is reloaded after this many debounce
/// periods anyway.
const MAX_DELAY_FACTOR: u32 = 8;

pub(super) enum Msg {
    /// Something changed at these paths.
    Changed(Vec<PathBuf>),
    /// The watcher reported an error (for example, a dropped event
    /// queue), already logged: reload to be safe.
    Lost,
    Stop,
}

/// The watcher thread. Dropping it stops the thread and waits for it.
pub struct ConfigWatcher {
    tx: Sender<Msg>,
    thread: Option<JoinHandle<()>>,
}

impl ConfigWatcher {
    /// Watches `reloader`'s roots and, `debounce` after the last change in
    /// a burst, reloads and passes the outcome to `on_reload`, on the
    /// watcher thread. A root that does not exist yet is watched for from
    /// its nearest existing ancestor, so creating the user tree later
    /// works. Watch failures after startup go to `log`.
    ///
    /// Fails only if the file watcher cannot be created at all.
    pub fn start(
        reloader: Reloader,
        debounce: Duration,
        log: Log,
        on_reload: impl FnMut(Reload) + Send + 'static,
    ) -> Result<ConfigWatcher, notify::Error> {
        let (tx, rx) = channel();
        let events = tx.clone();
        let handler_log = log.clone();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            let msg = match event {
                Ok(e) if is_change(&e.kind) => Msg::Changed(e.paths),
                Ok(_) => return,
                Err(e) => {
                    handler_log(&format!("config watcher: {e}; reloading"));
                    Msg::Lost
                }
            };
            let _ = events.send(msg);
        })?;
        let mut watches = Watches::new(watcher, reloader.roots().to_vec(), log);
        watches.sync();
        let mut job = Job {
            watches,
            reloader,
            on_reload,
        };
        let thread = thread::Builder::new()
            .name("cabbie-config-watch".into())
            .spawn(move || debounce_loop(&rx, debounce, &mut job))
            .expect("spawn the config watcher thread");
        Ok(ConfigWatcher {
            tx,
            thread: Some(thread),
        })
    }
}

impl Drop for ConfigWatcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl fmt::Debug for ConfigWatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigWatcher").finish_non_exhaustive()
    }
}

/// Whether an event can change what a load reads. Opening, reading and
/// closing without writing cannot, and the reloader's own reads cause
/// exactly those, so counting them would reload forever.
pub(super) fn is_change(kind: &EventKind) -> bool {
    match kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => true,
        EventKind::Access(_) => false,
        _ => true,
    }
}

/// What the debounce loop drives.
pub(super) trait Batch {
    /// Whether a change at `paths` matters.
    fn relevant(&self, paths: &[PathBuf]) -> bool;
    /// Called once per burst of relevant changes.
    fn reload(&mut self);
}

struct Job<F> {
    watches: Watches,
    reloader: Reloader,
    on_reload: F,
}

impl<F: FnMut(Reload)> Batch for Job<F> {
    fn relevant(&self, paths: &[PathBuf]) -> bool {
        self.watches.relevant(paths)
    }

    fn reload(&mut self) {
        // Watch first, then read: a file written in between is then both
        // read now and reported again, never missed.
        self.watches.sync();
        (self.on_reload)(self.reloader.reload());
    }
}

/// Waits for a relevant change, then for `debounce` of quiet (at most
/// [`MAX_DELAY_FACTOR`] periods in all), then reloads `batch`. Returns on
/// [`Msg::Stop`] or when every sender is gone.
pub(super) fn debounce_loop(rx: &Receiver<Msg>, debounce: Duration, batch: &mut impl Batch) {
    let wants = |batch: &dyn Batch, msg: &Msg| match msg {
        Msg::Changed(paths) => batch.relevant(paths),
        Msg::Lost => true,
        Msg::Stop => false,
    };
    loop {
        match rx.recv() {
            Ok(Msg::Stop) | Err(_) => return,
            Ok(msg) if wants(&*batch, &msg) => {}
            Ok(_) => continue,
        }
        let deadline = Instant::now() + debounce * MAX_DELAY_FACTOR;
        let mut quiet_until = Instant::now() + debounce;
        loop {
            let now = Instant::now();
            let wait = quiet_until.min(deadline).saturating_duration_since(now);
            match rx.recv_timeout(wait) {
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(msg) if wants(&*batch, &msg) => quiet_until = Instant::now() + debounce,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => break,
            }
            if Instant::now() >= deadline {
                break;
            }
        }
        batch.reload();
    }
}

/// The OS watches that cover each root: the root itself, recursively, once
/// it exists, or else its nearest existing ancestor, non-recursively.
struct Watches {
    watcher: RecommendedWatcher,
    roots: Vec<PathBuf>,
    /// Watched path and whether recursively.
    active: BTreeMap<PathBuf, bool>,
    log: Log,
}

impl Watches {
    fn new(watcher: RecommendedWatcher, roots: Vec<PathBuf>, log: Log) -> Watches {
        Watches {
            watcher,
            roots,
            active: BTreeMap::new(),
            log,
        }
    }

    fn relevant(&self, paths: &[PathBuf]) -> bool {
        relevant(&self.roots, paths)
    }

    /// Moves the watches to where the roots are now. Every watch is set
    /// again, not only those whose target changed: a root replaced within
    /// one burst (renamed away and another put in its place, or removed and
    /// made again) is at the same path, but its old watch followed the old
    /// directory or went with it, and the path alone cannot tell (a new
    /// directory may even reuse the old inode number). A change between the
    /// unwatch and the watch is covered by the read that follows.
    fn sync(&mut self) {
        let wanted: BTreeMap<PathBuf, bool> = self.roots.iter().filter_map(|r| target(r)).fold(
            BTreeMap::new(),
            |mut m, (path, recursive)| {
                let e = m.entry(path).or_insert(false);
                *e |= recursive;
                m
            },
        );
        for path in std::mem::take(&mut self.active).into_keys() {
            // A watch on a removed directory is already gone.
            let _ = self.watcher.unwatch(&path);
        }
        for (path, recursive) in wanted {
            let mode = if recursive {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            match self.watcher.watch(&path, mode) {
                Ok(()) => {
                    self.active.insert(path, recursive);
                }
                Err(e) => (self.log)(&format!("cannot watch {}: {e}", path.display())),
            }
        }
    }
}

/// Whether a change at any of `paths` can affect one of `roots`: a path
/// inside a root, or an ancestor of one (the root being created or
/// removed). An event without paths (a rescan) always is. Paths compare by
/// component, so `/a/keys-old` is not inside `/a/keys`.
pub(super) fn relevant(roots: &[PathBuf], paths: &[PathBuf]) -> bool {
    paths.is_empty()
        || paths
            .iter()
            .any(|p| roots.iter().any(|r| p.starts_with(r) || r.starts_with(p)))
}

/// What to watch for `root`: itself recursively when it is a directory,
/// else its nearest existing ancestor directory, non-recursively.
pub(super) fn target(root: &Path) -> Option<(PathBuf, bool)> {
    if root.is_dir() {
        return Some((root.to_path_buf(), true));
    }
    root.ancestors()
        .skip(1)
        .find(|a| a.is_dir())
        .map(|a| (a.to_path_buf(), false))
}
