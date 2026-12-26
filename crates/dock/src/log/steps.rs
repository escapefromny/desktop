//! Where the program's start goes, with `EFNY_DOCK_DEBUG=1`: one line per
//! step, with the time since `main` began, each step once however often
//! it happens (a run of the program starts once). Quiet otherwise.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use super::{debug_on, line};

/// The steps from `main` to the dock's first frame. Those on the main
/// thread and then gpui's come in this order; [`Step::Font`] and
/// [`Step::Pictures`] are reached on threads of their own beside gpui's
/// start, so either may come before [`Step::Gpui`] or after
/// [`Step::Launched`] (the pictures always before [`Step::Show`], which
/// waits for the tiles they are made for; the font even after the window).
/// An order in the log is not a cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The program's hello is written.
    Hello,
    /// The host's hello came back.
    Handshake,
    /// The labels' fonts are found: the desktop's font looked up, the
    /// system's fonts loaded and the family's files read (`art::warm`, on a
    /// thread of its own, beside gpui's start).
    Font,
    /// gpui is asked to start.
    Gpui,
    /// gpui is connected to the display and running.
    Launched,
    /// The first tiles have their pictures (on the reader thread).
    Pictures,
    /// Config, screen and tiles are in: the dock window is asked for.
    Show,
    /// The dock window is open.
    Window,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Step::Hello => "wrote its hello",
            Step::Handshake => "heard the host's hello",
            Step::Font => "found the labels' font",
            Step::Gpui => "starting gpui",
            Step::Launched => "gpui is running",
            Step::Pictures => "the first tiles have their pictures",
            Step::Show => "has config, screen and tiles: opening the window",
            Step::Window => "the window is open",
        }
    }

    fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

static EPOCH: OnceLock<Instant> = OnceLock::new();
static SEEN: AtomicU32 = AtomicU32::new(0);

/// When the program started (`main`'s first instant); only the first call counts.
pub fn set_epoch(at: Instant) {
    let _ = EPOCH.set(at);
}

/// Whether `step` is new in `seen`; marks it.
fn first(seen: &AtomicU32, step: Step) -> bool {
    seen.fetch_or(step.bit(), Ordering::Relaxed) & step.bit() == 0
}

/// The line for `step` reached `ms` after the start.
fn text(step: Step, ms: f64) -> String {
    format!("start: {} at {ms:.0} ms", step.label())
}

/// Logs `step` the first time it is reached, with `EFNY_DOCK_DEBUG=1`.
pub fn step(step: Step) {
    if !debug_on() || !first(&SEEN, step) {
        return;
    }
    let ms = EPOCH
        .get()
        .map_or(0.0, |e| e.elapsed().as_secs_f64() * 1000.0);
    line(text(step, ms));
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Step; 8] = [
        Step::Hello,
        Step::Handshake,
        Step::Font,
        Step::Gpui,
        Step::Launched,
        Step::Pictures,
        Step::Show,
        Step::Window,
    ];

    #[test]
    fn each_step_is_first_once_and_apart_from_the_others() {
        let seen = AtomicU32::new(0);
        for s in ALL {
            assert!(first(&seen, s), "{s:?} first");
            assert!(!first(&seen, s), "{s:?} again");
        }
        let bits: Vec<u32> = ALL.iter().map(|s| s.bit()).collect();
        let mut sorted = bits.clone();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len(), "distinct bits {bits:?}");
        assert_eq!(seen.load(Ordering::Relaxed), (1 << ALL.len()) - 1);
    }

    #[test]
    fn a_step_line_names_the_step_and_whole_milliseconds() {
        assert_eq!(
            text(Step::Window, 412.6),
            "start: the window is open at 413 ms"
        );
        assert_eq!(text(Step::Hello, 0.2), "start: wrote its hello at 0 ms");
        let labels: Vec<_> = ALL.iter().map(|s| s.label()).collect();
        let mut unique = labels.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), labels.len(), "{labels:?}");
    }
}
