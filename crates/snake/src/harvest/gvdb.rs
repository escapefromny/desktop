//! A native reader for GVDB files, the on-disk format of GResource bundles.
//!
//! Layout (little-endian): a 24-byte header (`"GVariant"`, version 0,
//! options, root pointer), then hash tables of 24-byte items. Every pointer
//! is relative to the start of the file. The header records no length, so
//! opening a file walks every pointer: that both validates a candidate
//! (a `"GVariant"` string in a binary is rejected because its pointers go
//! nowhere) and gives the exact length as the largest end offset.

use super::counters::{named, walked};

mod lookup;

pub const MAGIC: &[u8; 8] = b"GVariant";
const HEADER_LEN: usize = 24;
const ITEM_LEN: usize = 24;
const NO_PARENT: u32 = u32::MAX;
const MAX_TABLE_DEPTH: usize = 8;
/// Most nested tables one file may contain (bounds hostile input).
const MAX_TABLES: usize = 256;
/// Most words (hash buckets, items and list entries, over all tables) one
/// open may walk. Real bundles have a few per resource; this bounds the
/// work a hostile file (say, many items sharing one huge list) can cause.
pub const MAX_WALK: usize = 1 << 18;
/// Longest full key (a resource path; real ones are well under 200 bytes).
pub const MAX_KEY_LEN: usize = 4096;
/// Deepest parent chain behind a full key (one link per path segment).
pub const MAX_KEY_DEPTH: usize = 64;
/// Most entries [`Gvdb::entries`] and [`Gvdb::names`] return per file
/// (Files ships 63 resources; GTK's own bundle a few thousand).
pub const MAX_ENTRIES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GvdbError(pub &'static str);

impl std::fmt::Display for GvdbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

#[derive(Debug, Clone, Copy)]
struct Item {
    hash: u32,
    parent: u32,
    key: (usize, usize),
    kind: u8,
    value: (usize, usize),
}

/// An opened GVDB file. `data` may extend past the file's end; `len()` is
/// the length the pointer walk found.
#[derive(Debug)]
pub struct Gvdb<'a> {
    data: &'a [u8],
    len: usize,
    buckets: Vec<u32>,
    items: Vec<Item>,
}

fn u32_at(d: &[u8], off: usize) -> Option<u32> {
    let b = d.get(off..off.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

#[allow(dead_code)] // used by lookup
/// GVDB's hash: djb2 over the key's bytes taken as signed chars.
pub fn djb_hash(key: &str) -> u32 {
    key.bytes().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b as i8 as i32 as u32))
}

/// Read a pointer (start, end) at `off` and check it lies inside `d` with
/// the given alignment.
fn pointer(d: &[u8], off: usize, align: usize) -> Result<(usize, usize), GvdbError> {
    let start = u32_at(d, off).ok_or(GvdbError("pointer out of range"))? as usize;
    let end = u32_at(d, off + 4).ok_or(GvdbError("pointer out of range"))? as usize;
    if start > end || end > d.len() {
        return Err(GvdbError("pointer out of range"));
    }
    if !start.is_multiple_of(align) {
        return Err(GvdbError("misaligned pointer"));
    }
    Ok((start, end))
}

struct Table {
    buckets: Vec<u32>,
    items: Vec<Item>,
}

struct Walk {
    max_end: usize,
    tables: usize,
    words: usize,
}

impl Walk {
    fn spend(&mut self, n: usize) -> Result<(), GvdbError> {
        self.words = self.words.saturating_add(n);
        if self.words > MAX_WALK {
            return Err(GvdbError("too large to walk"));
        }
        walked(n);
        Ok(())
    }
}

/// Parse the hash table at `range`, recursing into nested tables, and
/// raise `w.max_end` to the end of everything it points at.
fn walk_table(d: &[u8], range: (usize, usize), depth: usize, w: &mut Walk) -> Result<Table, GvdbError> {
    w.tables += 1;
    if depth > MAX_TABLE_DEPTH || w.tables > MAX_TABLES {
        return Err(GvdbError("too many nested tables"));
    }
    let (start, end) = range;
    w.max_end = w.max_end.max(end);
    let size = end - start;
    if size < 8 {
        return Err(GvdbError("hash table too small"));
    }
    let n_bloom = (u32_at(d, start).unwrap() & ((1 << 27) - 1)) as usize;
    let n_buckets = u32_at(d, start + 4).unwrap() as usize;
    let fixed = n_bloom
        .checked_add(n_buckets)
        .and_then(|n| n.checked_mul(4))
        .and_then(|n| n.checked_add(8))
        .filter(|n| *n <= size)
        .ok_or(GvdbError("hash table header out of range"))?;
    if !(size - fixed).is_multiple_of(ITEM_LEN) {
        return Err(GvdbError("hash table size is not a whole number of items"));
    }
    let n_items = (size - fixed) / ITEM_LEN;
    w.spend(n_buckets + n_items)?;
    let buckets_at = start + 8 + n_bloom * 4;
    let buckets = (0..n_buckets).map(|i| u32_at(d, buckets_at + i * 4).unwrap()).collect();
    let items_at = start + fixed;
    let mut items = Vec::with_capacity(n_items);
    for i in 0..n_items {
        let at = items_at + i * ITEM_LEN;
        let parent = u32_at(d, at + 4).unwrap();
        if parent != NO_PARENT && parent as usize >= n_items {
            return Err(GvdbError("item parent out of range"));
        }
        let key_start = u32_at(d, at + 8).unwrap() as usize;
        let key_size = u16::from_le_bytes([d[at + 12], d[at + 13]]) as usize;
        let key_end = key_start + key_size;
        if key_end > d.len() {
            return Err(GvdbError("item key out of range"));
        }
        w.max_end = w.max_end.max(key_end);
        let kind = d[at + 14];
        let value = match kind {
            b'v' => pointer(d, at + 16, 8)?,
            b'L' => {
                let p = pointer(d, at + 16, 4)?;
                if !(p.1 - p.0).is_multiple_of(4) {
                    return Err(GvdbError("list size is not a whole number of entries"));
                }
                w.spend((p.1 - p.0) / 4)?;
                for k in (p.0..p.1).step_by(4) {
                    if u32_at(d, k).unwrap() as usize >= n_items {
                        return Err(GvdbError("list entry out of range"));
                    }
                }
                p
            }
            b'H' => {
                let p = pointer(d, at + 16, 4)?;
                walk_table(d, p, depth + 1, w)?;
                p
            }
            _ => return Err(GvdbError("unknown item type")),
        };
        w.max_end = w.max_end.max(value.1);
        items.push(Item { hash: u32_at(d, at).unwrap(), parent, key: (key_start, key_end), kind, value });
    }
    Ok(Table { buckets, items })
}

/// The root table's pointer, after checking the header.
fn root(data: &[u8]) -> Result<(usize, usize), GvdbError> {
    if data.len() < HEADER_LEN || &data[..8] != MAGIC {
        return Err(GvdbError("no GVDB header"));
    }
    if u32_at(data, 8) != Some(0) {
        return Err(GvdbError("unsupported GVDB version"));
    }
    let root = pointer(data, 16, 4)?;
    if root.0 < HEADER_LEN {
        return Err(GvdbError("root table overlaps the header"));
    }
    Ok(root)
}

impl<'a> Gvdb<'a> {
    /// Open a GVDB file that starts at `data[0]`. Fails unless the header
    /// is valid and every pointer stays inside `data`.
    pub fn open(data: &'a [u8]) -> Result<Self, GvdbError> {
        let root = root(data)?;
        let mut walk = Walk { max_end: HEADER_LEN, tables: 0, words: 0 };
        let table = walk_table(data, root, 0, &mut walk)?;
        Ok(Gvdb { data, len: walk.max_end, buckets: table.buckets, items: table.items })
    }

    /// True when `data` starts with a plausible header (magic, version 0,
    /// a root pointer inside `data`): a cheap test before [`Self::open`].
    pub fn has_header(data: &[u8]) -> bool {
        root(data).is_ok()
    }

    /// The exact length of the file, as found by the pointer walk.
    pub fn len(&self) -> usize {
        self.len
    }

    fn key(&self, item: &Item) -> &'a [u8] {
        &self.data[item.key.0..item.key.1]
    }

    /// The full key of item `i`: its parents' keys followed by its own.
    /// None for a parent cycle, a chain deeper than [`MAX_KEY_DEPTH`], a
    /// key longer than [`MAX_KEY_LEN`] or one that is not UTF-8.
    fn full_key(&self, i: usize) -> Option<String> {
        String::from_utf8(self.raw_key(i)?).ok()
    }

    /// [`Self::full_key`]'s bytes, built before the UTF-8 check.
    fn raw_key(&self, i: usize) -> Option<Vec<u8>> {
        let mut parts = Vec::new();
        let mut len = 0usize;
        let mut cur = i as u32;
        for _ in 0..MAX_KEY_DEPTH {
            let item = &self.items[cur as usize];
            let key = self.key(item);
            len += key.len();
            if len > MAX_KEY_LEN {
                return None;
            }
            parts.push(key);
            if item.parent == NO_PARENT {
                parts.reverse();
                named(len);
                return Some(parts.concat());
            }
            cur = item.parent;
        }
        None // a cycle or an absurdly deep chain
    }

    /// How many value (`v`) items the file holds, named or not.
    pub fn value_items(&self) -> usize {
        self.items.iter().filter(|it| it.kind == b'v').count()
    }

    /// Value (`v`) entries' full keys and serialized values, in table
    /// order: at most [`MAX_ENTRIES`], skipping keys [`Self::full_key`]
    /// rejects. Compare with [`Self::value_items`] to see what was left out.
    #[allow(dead_code)] // API for the tests; the scan uses entries_within.
    pub fn entries(&self) -> Vec<(String, &'a [u8])> {
        self.entries_within(&mut 0, usize::MAX).0
    }

    /// [`Self::entries`], adding the bytes of every name built (UTF-8 or
    /// not) to `spent` and stopping once it reaches `limit` (at most one
    /// name past it). Also returns how many value items were never looked
    /// at, because of [`MAX_ENTRIES`] or `limit`; the rest of those left
    /// out were looked at and rejected.
    pub fn entries_within(&self, spent: &mut usize, limit: usize) -> (Vec<(String, &'a [u8])>, usize) {
        let mut out = Vec::new();
        let mut unread = self.value_items();
        for (i, item) in self.items.iter().enumerate() {
            if item.kind != b'v' {
                continue;
            }
            if out.len() >= MAX_ENTRIES || *spent >= limit {
                break;
            }
            unread -= 1;
            if let Some(raw) = self.raw_key(i) {
                *spent = spent.saturating_add(raw.len());
                if let Ok(name) = String::from_utf8(raw) {
                    out.push((name, &self.data[item.value.0..item.value.1]));
                }
            }
        }
        (out, unread)
    }
}
