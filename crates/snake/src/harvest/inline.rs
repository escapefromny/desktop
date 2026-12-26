//! Inline `<interface ...>...</interface>` documents: GtkBuilder XML
//! stored as plain strings in the binary, outside any known bundle.

use super::counters::work;
use super::model::{Provenance, ResourceOrigin};
use super::scan::{inside, ScanResult, UiDoc, MAX_INLINE};
use memchr::memmem;
use std::path::Path;

/// What is known about the chunks that end at one `</interface>`.
struct Close {
    end: usize,
    /// The first NUL at or after `nul_from` and before `end`, if any.
    nul_from: usize,
    nul: Option<usize>,
    /// `valid_from..valid_to` is valid UTF-8 (`valid_to` is `end` or the
    /// first invalid byte).
    valid_from: usize,
    valid_to: usize,
}

/// Inline `<interface ...>...</interface>` documents outside known bundles.
///
/// Linear in `data`: hits share the search for their `</interface>` (when
/// there is none, the scan ends), the search for a NUL before it, and the
/// UTF-8 check, and a hit whose chunk holds a NUL or bad UTF-8 skips every
/// later hit before that byte, since their chunks hold it too. (Hits are
/// at `<`, a char boundary, so validity from an earlier hit carries over.)
pub(super) fn scan_inline(file: &Path, data: &[u8], covered: &[(usize, usize)], r: &mut ScanResult) {
    const OPEN: &[u8] = b"<interface";
    const CLOSE: &[u8] = b"</interface>";
    let mut skip_until = 0usize;
    let mut c: Option<Close> = None;
    for at in memmem::find_iter(data, OPEN) {
        if at < skip_until || inside(covered, at) {
            continue;
        }
        if !data.get(at + OPEN.len()).is_some_and(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/')) {
            continue;
        }
        let c = match c.as_mut() {
            Some(c) if c.end > at => c,
            _ => {
                let Some(k) = memmem::find(&data[at..], CLOSE) else { break };
                work(k + CLOSE.len());
                let end = at + k + CLOSE.len();
                c.insert(Close { end, nul_from: end, nul: None, valid_from: end, valid_to: end })
            }
        };
        let end = c.end;
        if end - at > MAX_INLINE {
            continue;
        }
        if !(c.nul_from <= at && c.nul.is_none_or(|p| p >= at)) {
            c.nul = memchr::memchr(0, &data[at..end]).map(|k| at + k);
            c.nul_from = at;
            work(c.nul.map_or(end, |p| p + 1) - at);
        }
        if let Some(p) = c.nul {
            skip_until = p;
            continue;
        }
        if !(c.valid_from <= at && at <= c.valid_to) {
            c.valid_to = match std::str::from_utf8(&data[at..end]) {
                Ok(_) => end,
                Err(e) => at + e.valid_up_to(),
            };
            c.valid_from = at;
            work(c.valid_to - at);
        }
        if c.valid_to < end {
            skip_until = c.valid_to;
            continue;
        }
        skip_until = end;
        let Ok(text) = std::str::from_utf8(&data[at..end]) else { continue };
        work(end - at);
        if let Some(why) = r.no_room(text.len(), 0) {
            r.warn(|| format!("{} inline document at {at}: skipped, {why}", file.display()));
            continue;
        }
        let provenance = Provenance { file: file.to_path_buf(), origin: ResourceOrigin::Inline { offset: at as u64 } };
        r.keep(UiDoc { provenance, text: text.to_string() });
    }
}
