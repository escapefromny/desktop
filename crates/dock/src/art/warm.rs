//! The labels' fonts looked up as the program starts, on a thread of their
//! own: the lookup (the desktop's font setting, fontconfig, the system's
//! fonts and the label family's files read) can take seconds, and is the
//! program's own start work, so it is done beside gpui's start, not on the
//! first frame's path, and the start's steps can say when it ends.
use std::io;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::fonts;

/// What looking the fonts up found: the labels' family, and how long the
/// lookup took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub family: String,
    pub took: Duration,
}

/// Looks the labels' fonts up on a thread of its own and calls `done` with
/// what it found once it has. A label measured before then waits for the
/// same lookup rather than making another.
pub fn fonts(done: impl FnOnce(Found) + Send + 'static) -> io::Result<()> {
    by(|| fonts::options().font_family.clone(), done).map(drop)
}

/// As [`fonts`], looking up with `look`.
pub(crate) fn by(
    look: impl FnOnce() -> String + Send + 'static,
    done: impl FnOnce(Found) + Send + 'static,
) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("efny-dock fonts".into())
        .spawn(move || {
            let start = Instant::now();
            let family = look();
            done(Found {
                family,
                took: start.elapsed(),
            });
        })
}
