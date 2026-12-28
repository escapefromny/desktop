//! The page thread: stacks and subfolders take long to draw (a big folder,
//! the Applications stack), so they are made here and the tiles never wait
//! for them. Pages queued behind a newer one for the same stack are
//! skipped, and a scale change redraws the ones kept.
use std::sync::mpsc::{Receiver, TryRecvError};

use async_channel::Sender;

use super::Event;
use crate::art::icons::{self, Icons, Stamp};
use crate::art::page::{prepared, stamps};
use crate::protocol::{Display, Page, View};

/// Stacks whose last page is kept to redraw at a new scale; more stacks
/// than a dock has.
pub(super) const KEPT: usize = 64;

/// The most memory ([`Page::bytes`]) the kept pages hold besides the
/// latest, which is always kept: [`KEPT`] of the longest lines would hold
/// some 500 MB, a 1000-item Applications page about 200 KB.
pub(super) const KEPT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug)]
pub enum Job {
    Stack {
        view: View,
        display: Display,
        page: Page,
    },
    Subfolder(Page),
    /// The display's scale, sanitized.
    Scale(f64),
    /// The stack keys the tiles have now: forget the others.
    Keep(Vec<String>),
}

impl Job {
    /// Two pages in one slot: only the later one is made.
    fn slot(&self) -> Option<(bool, &str)> {
        match self {
            Job::Stack { page, .. } => Some((true, &page.key)),
            Job::Subfolder(page) => Some((false, &page.key)),
            Job::Scale(_) | Job::Keep(_) => None,
        }
    }
}

struct Kept {
    view: View,
    display: Display,
    page: Page,
    bytes: usize,
    stamps: Vec<Option<Stamp>>,
}

struct Pages {
    scale: f64,
    /// Oldest first, each with what it holds.
    kept: Vec<Kept>,
    cache: Icons,
    inbox: Sender<Event>,
}

impl Pages {
    /// Keeps `page`, and before it as many as fit in [`KEPT`] and
    /// [`KEPT_BYTES`].
    fn keep(&mut self, view: View, display: Display, page: &Page, stamps: Vec<Option<Stamp>>) {
        self.kept.retain(|k| k.page.key != page.key);
        self.kept.push(Kept {
            view,
            display,
            page: page.clone(),
            bytes: page.bytes(),
            stamps,
        });
        let older = |k: &[Kept]| k.iter().rev().skip(1).map(|e| e.bytes).sum::<usize>();
        while self.kept.len() > KEPT || older(&self.kept) > KEPT_BYTES {
            self.kept.remove(0);
        }
    }

    /// Makes `job`; false when the UI is gone.
    fn run(&mut self, job: Job, later: &[Job]) -> bool {
        let superseded = |slot: (bool, &str)| later.iter().any(|j| j.slot() == Some(slot));
        match &job {
            Job::Stack {
                view,
                display,
                page,
            } => {
                if superseded((true, &page.key)) {
                    self.keep(*view, *display, page, Vec::new());
                    return true;
                }
                let now = stamps(page, *view);
                let made = prepared(page, *view, *display, self.scale, &mut self.cache);
                self.keep(*view, *display, page, now);
                self.inbox.send_blocking(Event::Stack(made)).is_ok()
            }
            Job::Subfolder(page) => {
                if superseded((false, &page.key)) {
                    return true;
                }
                let made = prepared(
                    page,
                    View::Grid,
                    Display::Folder,
                    self.scale,
                    &mut self.cache,
                );
                self.inbox.send_blocking(Event::Subfolder(made)).is_ok()
            }
            Job::Scale(scale) => {
                if *scale == self.scale {
                    return true;
                }
                self.scale = *scale;
                for k in &mut self.kept {
                    if superseded((true, &k.page.key)) {
                        continue;
                    }
                    k.stamps = stamps(&k.page, k.view);
                    let made = prepared(&k.page, k.view, k.display, self.scale, &mut self.cache);
                    if self.inbox.send_blocking(Event::Stack(made)).is_err() {
                        return false;
                    }
                }
                true
            }
            Job::Keep(keys) => {
                self.kept.retain(|k| keys.contains(&k.page.key));
                for k in &mut self.kept {
                    if superseded((true, &k.page.key)) {
                        continue;
                    }
                    let now = stamps(&k.page, k.view);
                    if now != k.stamps {
                        k.stamps = now;
                        let made =
                            prepared(&k.page, k.view, k.display, self.scale, &mut self.cache);
                        if self.inbox.send_blocking(Event::Stack(made)).is_err() {
                            return false;
                        }
                    }
                }
                true
            }
        }
    }
}

/// Makes pages from `jobs` until either end goes.
pub fn run(jobs: Receiver<Job>, inbox: Sender<Event>) {
    let mut pages = Pages {
        scale: 1.0,
        kept: Vec::new(),
        cache: icons::cache(),
        inbox,
    };
    while let Ok(first) = jobs.recv() {
        let mut batch = vec![first];
        loop {
            match jobs.try_recv() {
                Ok(job) => batch.push(job),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        // At most PAGE_QUEUE + 1 jobs, so taking from the front is cheap.
        while !batch.is_empty() {
            let job = batch.remove(0);
            if !pages.run(job, &batch) {
                return;
            }
        }
    }
}
