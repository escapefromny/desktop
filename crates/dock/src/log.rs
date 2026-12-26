//! The program's log: stderr, where the host's journal picks it up (stdout
//! is the protocol). Quiet in normal operation: what failed and why, once
//! for anything that could repeat. `EFNY_DOCK_DEBUG=1` adds timings.
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::fmt::Display;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

mod steps;
pub use steps::{Step, set_epoch, step};

static DEBUG: AtomicBool = AtomicBool::new(false);

/// How many distinct things [`once`] remembers; past that it logs nothing
/// new, so a stream of different broken icons cannot grow it.
const ONCE_MAX: usize = 256;

/// How much of a string from the host a log line shows, in bytes, and of a
/// rejected line ([`shown`], [`shown_bytes`]; `PROTOCOL.md`, "Lines").
pub const SHOWN: usize = 200;

/// Turns the timings on (from `EFNY_DOCK_DEBUG`).
pub fn set_debug(on: bool) {
    DEBUG.store(on, Ordering::Relaxed);
}

pub fn debug_on() -> bool {
    DEBUG.load(Ordering::Relaxed)
}

/// One line on stderr. A log that cannot be written is dropped: there is
/// nowhere left to say so.
pub fn line(message: impl Display) {
    #[cfg(test)]
    if sink::line(&message) {
        return;
    }
    // One write, so that a line is whole beside other threads' and other
    // processes' lines in the same log.
    let line = format!("efny-dock: {message}\n");
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
}

/// A timing or a step, only with `EFNY_DOCK_DEBUG=1`.
pub fn debug(message: impl Display) {
    if debug_on() {
        line(message);
    }
}

/// `text` (from the host, so of any length) as a log line shows it: quoted,
/// cut to its first [`SHOWN`] bytes and marked `…` when it was longer.
pub fn shown(text: &str) -> String {
    shown_to(text, SHOWN)
}

/// `text` as [`shown`] shows it, cut to its first `max` bytes instead.
pub fn shown_to(text: &str, max: usize) -> String {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let more = if end < text.len() { "…" } else { "" };
    format!("{:?}{more}", &text[..end])
}

/// `bytes` (a line from the host, so of any length and maybe not UTF-8) as
/// a log line shows it: its first [`SHOWN`] bytes, quoted, anything not
/// UTF-8 replaced, and marked `…` when it was longer.
pub fn shown_bytes(bytes: &[u8]) -> String {
    let end = bytes.len().min(SHOWN);
    let more = if end < bytes.len() { "…" } else { "" };
    format!("{:?}{more}", String::from_utf8_lossy(&bytes[..end]))
}

/// Logs `message` the first time `what` happens, never again. `what` may
/// be a path from the host, of any length: it is kept as a hash.
pub fn once(what: &str, message: impl Display) {
    #[cfg(test)]
    if let Some(first) = sink::first(what) {
        if first {
            line(message);
        }
        return;
    }
    static SEEN: OnceLock<Mutex<Seen>> = OnceLock::new();
    let seen = SEEN.get_or_init(Mutex::default);
    let first = seen.lock().is_ok_and(|mut s| s.first(what));
    if first {
        line(message);
    }
}

/// What [`once`] has logged: at most [`ONCE_MAX`] things, eight bytes each
/// however long their names. Two whose hashes collide are logged once
/// between them, which costs a log line and nothing else.
#[derive(Debug, Default)]
struct Seen(HashSet<u64>);

impl Seen {
    fn first(&mut self, what: &str) -> bool {
        let mut h = DefaultHasher::new();
        what.hash(&mut h);
        self.0.len() < ONCE_MAX && self.0.insert(h.finish())
    }
}

/// Lines dropped of one kind: the first is logged, the rest counted, and
/// the count is logged now and then (at 10, 100, 1000…) so a flood shows.
#[derive(Debug, Default)]
pub struct Tally {
    count: u64,
}

impl Tally {
    /// Counts one; true when it should be logged.
    pub fn note(&mut self) -> bool {
        self.count = self.count.saturating_add(1);
        let n = self.count;
        n == 1 || (n >= 10 && n.checked_ilog10().is_some_and(|d| 10u64.pow(d) == n))
    }

    pub fn count(&self) -> u64 {
        self.count
    }
}

/// What a test thread logs, kept instead of written, so a test can see
/// what a call site prints.
#[cfg(test)]
pub(crate) mod sink {
    use super::Seen;
    use std::cell::RefCell;
    use std::fmt::{Display, Write};

    thread_local! {
        static KEPT: RefCell<Option<(String, Seen)>> = const { RefCell::new(None) };
    }

    /// What `f` logs on this thread, as stderr would have it. [`super::once`]
    /// starts afresh inside, so what other tests logged hides nothing.
    pub(crate) fn logged(f: impl FnOnce()) -> String {
        KEPT.set(Some((String::new(), Seen::default())));
        f();
        KEPT.take().map(|(out, _)| out).unwrap_or_default()
    }

    /// Keeps `message` if this thread is in [`logged`].
    pub(super) fn line(message: &dyn Display) -> bool {
        KEPT.with_borrow_mut(|k| {
            k.as_mut()
                .map(|(out, _)| writeln!(out, "efny-dock: {message}"))
                .is_some()
        })
    }

    /// Whether `what` is new, if this thread is in [`logged`].
    pub(super) fn first(what: &str) -> Option<bool> {
        KEPT.with_borrow_mut(|k| k.as_mut().map(|(_, seen)| seen.first(what)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tally_logs_the_first_and_each_power_of_ten() {
        let mut t = Tally::default();
        let logged: Vec<u64> = (1..=12_000).filter(|_| t.note()).collect();
        assert_eq!(logged, [1, 10, 100, 1000, 10_000]);
        assert_eq!(t.count(), 12_000);
    }

    #[test]
    fn once_is_once_and_bounded() {
        let mut seen = Seen::default();
        assert!(seen.first("log test a"));
        assert!(!seen.first("log test a"));
        let new = (0..ONCE_MAX * 2)
            .filter(|i| seen.first(&format!("log test {i}")))
            .count();
        assert_eq!(new, ONCE_MAX - 1);
        assert!(!seen.first("log test never seen"));
        assert!(!seen.first("log test a"), "still once");
    }

    #[test]
    fn once_tells_apart_long_names_that_differ_only_at_their_ends() {
        let mut seen = Seen::default();
        // Names of 1 MiB that differ only at their ends: each is its own.
        let mut name = "x".repeat(1 << 20);
        for i in 0..ONCE_MAX {
            name.truncate((1 << 20) - 8);
            name.push_str(&format!("{i:08}"));
            assert!(seen.first(&name), "{i}");
            assert!(!seen.first(&name), "{i} twice");
        }
        assert!(!seen.first("past the bound"));
    }

    #[test]
    fn shown_is_bounded_and_cut_whole_characters() {
        assert_eq!(shown("/a/b.svg"), "\"/a/b.svg\"");
        assert_eq!(shown(""), "\"\"");
        let exact = "a".repeat(SHOWN);
        assert_eq!(shown(&exact), format!("{exact:?}"));
        let long = "a".repeat(4 << 20);
        assert_eq!(shown(&long), format!("{:?}…", &long[..SHOWN]));
        // A cut inside a character takes it out whole.
        let wide = format!("{}é{}", "a".repeat(SHOWN - 1), "b".repeat(10));
        assert_eq!(shown(&wide), format!("{:?}…", "a".repeat(SHOWN - 1)));
        // Escapes make it longer than SHOWN, but never unbounded.
        let controls = "\u{1}".repeat(1 << 20);
        assert!(shown(&controls).len() <= 6 * SHOWN + 8);
    }

    #[test]
    fn shown_to_cuts_at_its_own_bound() {
        assert_eq!(shown_to("abcd", 4), "\"abcd\"");
        assert_eq!(shown_to("abcde", 4), "\"abcd\"…");
        assert_eq!(shown_to("abc", 0), "\"\"…");
        assert_eq!(shown_to("", 0), "\"\"");
        assert_eq!(shown_to("aé", 2), "\"a\"…", "a character is cut out whole");
        assert_eq!(shown_to(&"a".repeat(SHOWN + 1), SHOWN + 1).len(), SHOWN + 3);
    }

    #[test]
    fn shown_bytes_cuts_at_the_same_bound_and_takes_any_bytes() {
        assert_eq!(shown_bytes(b"{\"type\":1}"), "\"{\\\"type\\\":1}\"");
        assert_eq!(shown_bytes(b""), "\"\"");
        let exact = "a".repeat(SHOWN);
        assert_eq!(shown_bytes(exact.as_bytes()), format!("{exact:?}"));
        let over = "a".repeat(SHOWN + 1);
        assert_eq!(shown_bytes(over.as_bytes()), format!("{exact:?}…"));
        // The same cut as a host string's, byte for byte.
        assert_eq!(shown_bytes(over.as_bytes()), shown(&over));
        let long = vec![b'a'; 4 << 20];
        assert_eq!(shown_bytes(&long), format!("{exact:?}…"));
        // Not UTF-8: replaced, not refused, and still bounded.
        assert_eq!(shown_bytes(&[b'a', 0xff, b'b']), "\"a\u{fffd}b\"");
        let bad = vec![0xff; 1 << 20];
        let out = shown_bytes(&bad);
        assert!(
            out.ends_with('…') && out.len() <= 3 * SHOWN + 8,
            "{}",
            out.len()
        );
    }

    #[test]
    fn a_test_sees_what_it_logs_and_nothing_reaches_stderr() {
        let out = sink::logged(|| {
            line("one");
            once("log sink", "two");
            once("log sink", "not again");
        });
        assert_eq!(out, "efny-dock: one\nefny-dock: two\n");
        // Afresh each time, and nothing kept outside.
        let again = sink::logged(|| once("log sink", "two"));
        assert_eq!(again, "efny-dock: two\n");
        assert_eq!(sink::logged(|| {}), "");
    }
}
