//! Bounds on work for hostile input (the H1 review's CPU probes),
//! asserted by counting work done or entries returned, not by timing.

use super::support::hostile::*;
use super::support::{ElfBuilder, GResourceBuilder};
use crate::harvest::counters::{INLINE_WORK, NAMED, WALKED};
use crate::harvest::gvdb::{Gvdb, MAX_ENTRIES, MAX_KEY_LEN, MAX_WALK};
use crate::harvest::scan::{scan, ScanDirs, ScanResult, MAX_BLOB_CANDIDATES, MAX_NAME_BYTES, MAX_WARNINGS};
use crate::harvest::xml;
use std::path::Path;

const MIB: usize = 1024 * 1024;

fn run(data: &[u8]) -> ScanResult {
    scan(Path::new("/fixture/bin/app"), data, None, &ScanDirs::default())
}

/// Bytes the inline scan examines for `data`. Each byte is searched for
/// the close, for a NUL and for bad UTF-8, and copied, at most once each:
/// at most 4x the input. (The GVDB and bundle passes do not count here.)
fn inline_work(data: &[u8]) -> (usize, ScanResult) {
    INLINE_WORK.with(|w| w.set(0));
    let r = run(data);
    (INLINE_WORK.with(|w| w.get()), r)
}

/// H1-4, probe 3: unclosed `<interface ` hits each searched an
/// overlapping 1 MiB window (1 MB of them: 1.3 s in release).
#[test]
fn h1_4_the_inline_scan_is_linear() {
    let unclosed = "<interface ".repeat(MIB / 11);
    let (work, r) = inline_work(unclosed.as_bytes());
    assert!(r.docs.is_empty());
    assert!(work <= unclosed.len(), "examined {work} bytes");
    // Closed, but each chunk holds a NUL, bad UTF-8, or is too long (the
    // hits that reach the close make one document).
    let mut nul = "<interface \0".repeat(MIB / 12);
    nul.push_str("</interface>");
    let mut bad = b"<interface \xff".repeat(MIB / 12);
    bad.extend_from_slice(b"</interface>");
    let mut far = "<interface ".repeat(MIB / 11 + 1);
    far.push_str("</interface>");
    for (data, docs) in [(nul.as_bytes(), 0), (&bad, 0), (far.as_bytes(), 1)] {
        let (work, r) = inline_work(data);
        assert_eq!(r.docs.len(), docs, "the far close still ends one document in reach");
        assert!(work <= 4 * data.len(), "examined {work} of {} bytes", data.len());
    }
    // Valid UTF-8 to the close, with a NUL after every hit.
    let mut nuls = "<interface é\0".repeat(MIB / 14);
    nuls.push_str("</interface>");
    let (work, r) = inline_work(nuls.as_bytes());
    assert!(r.docs.is_empty());
    assert!(work <= 4 * nuls.len(), "examined {work} of {} bytes", nuls.len());
    // A good document after a hostile prefix is still found.
    let mut mixed = "<interface \0".repeat(10_000).into_bytes();
    mixed.extend_from_slice(b"</interface>\n<interface><menu id=\"m\"/></interface>");
    let (work, r) = inline_work(&mixed);
    assert_eq!(r.docs.len(), 1);
    assert_eq!(r.docs[0].text, "<interface><menu id=\"m\"/></interface>");
    assert!(work <= 4 * mixed.len());
}

fn walked(f: impl FnOnce()) -> usize {
    WALKED.with(|w| w.set(0));
    f();
    WALKED.with(|w| w.get())
}

/// H1-5, probe 4: 2000 list items sharing one list of 1 Mi entries (a
/// 4 MB file) re-walked the list per item: 0.8 s in release.
#[test]
fn h1_5_list_entries_are_walked_within_a_budget() {
    let d = shared_list(2000, 1 << 20);
    let w = walked(|| assert_eq!(Gvdb::open(&d).unwrap_err().0, "too large to walk"));
    assert!(w <= MAX_WALK, "walked {w}");
    let d = shared_list(10, 1000);
    let w = walked(|| assert!(Gvdb::open(&d).is_ok()));
    assert_eq!(w, 1 + 10 + 10 * 1000, "buckets, items, list entries");
    // A real-sized bundle is far inside the budget.
    let mut b = GResourceBuilder::new();
    for i in 0..3000 {
        b = b.file(&format!("/org/example/App/icons/{}/{i}.png", i % 50), b"x");
    }
    let d = b.build();
    let w = walked(|| assert_eq!(Gvdb::open(&d).unwrap().entries().len(), 3000));
    assert!(w < MAX_WALK / 10, "walked {w}");
}

/// H1-5, probe 5: 1000 headers over one 50,000-item table that fails at
/// its last item walked the table 1000 times.
#[test]
fn h1_5_gvdb_candidates_per_binary_are_capped() {
    let d = many_headers(1000, 50_000);
    let mut r = None;
    let w = walked(|| r = Some(run(&d)));
    let r = r.unwrap();
    assert!(r.docs.is_empty());
    assert!(w <= MAX_BLOB_CANDIDATES * (2 + 50_000), "walked {w}");
    assert!(r.warnings.iter().any(|x| x.contains("over 64 GVDB headers")), "{:?}", r.warnings);
    // "GVariant" strings without a plausible header do not count.
    let mut text = b"GVariant type string\0".repeat(1000);
    text.extend_from_slice(&GResourceBuilder::new().file("/a.ui", b"<interface/>").build());
    let r = run(&text);
    assert_eq!(r.docs.len(), 1);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

/// H1-22: once [`MAX_WARNINGS`] are kept, later warnings are counted
/// but their text is not built.
#[test]
fn h1_22_warnings_past_the_cap_are_not_built() {
    let mut r = ScanResult::default();
    let mut built = 0;
    for i in 0..MAX_WARNINGS + 10 {
        r.warn(|| {
            built += 1;
            format!("w{i}")
        });
    }
    assert_eq!(built, MAX_WARNINGS);
    assert_eq!(r.warnings.len(), MAX_WARNINGS);
    assert_eq!(r.warnings.last().unwrap(), &format!("w{}", MAX_WARNINGS - 1));
    // The scan still reports how many were dropped.
    let mut b = GResourceBuilder::new();
    for i in 0..MAX_WARNINGS + 10 {
        b = b.file(&format!("/{i}.ui"), b"\xff");
    }
    let r = run(&b.build());
    assert_eq!(r.warnings.len(), MAX_WARNINGS + 1);
    assert_eq!(r.warnings.last().unwrap(), "10 more warnings not shown");
}

/// `n` value items sharing one key of `key_len` bytes ending in `ext`.
fn shared_key(n: usize, key_len: usize, ext: &[u8]) -> Vec<u8> {
    let key_at = table_tail(n) as u32;
    let items: Vec<[u8; 24]> = (0..n).map(|_| item(u32::MAX, (key_at, key_len as u16), b'v', (0, 0))).collect();
    let mut key = vec![b'k'; key_len - ext.len()];
    key.extend_from_slice(ext);
    gvdb_with(&items, &key)
}

/// The warning for `n` entries looked at and rejected.
fn rejected(n: usize) -> String {
    format!("/fixture/bin/app: {n} entries skipped (a key too long, too deep, cyclic or not UTF-8)")
}

/// The warning for `n` entries never looked at, the name budget spent.
fn past_limit(n: usize) -> String {
    format!("/fixture/bin/app: {n} entries not read, past the {MAX_NAME_BYTES}-byte harvest name limit")
}

fn named(data: &[u8]) -> (usize, ScanResult) {
    NAMED.with(|w| w.set(0));
    let r = run(data);
    (NAMED.with(|w| w.get()), r)
}

/// H1-22, probe H: bundles of 4096 entries with 4 KiB names, 16 MiB of
/// names each. Names built are charged per harvest: the third section
/// builds none, the second only the few the budget has left.
#[test]
fn h1_22_entry_names_are_charged_to_the_harvest() {
    let key_len = MAX_KEY_LEN - 3;
    let bundle = shared_key(MAX_ENTRIES, key_len, b".png");
    let mut b = ElfBuilder::new();
    for i in 0..3 {
        b = b.section(&format!(".gresource.{i}"), &bundle);
    }
    let (work, r) = named(&b.build());
    assert_eq!(work, r.name_bytes);
    assert!(work <= MAX_NAME_BYTES + MAX_KEY_LEN, "built {work} name bytes");
    assert!(work >= MAX_NAME_BYTES, "the budget is used up, not refused early: {work}");
    let skipped = MAX_ENTRIES - MAX_NAME_BYTES.div_ceil(key_len) % MAX_ENTRIES;
    assert_eq!(r.warnings[0], format!("/fixture/bin/app: {skipped} entries not read, past the {MAX_NAME_BYTES}-byte harvest name limit"));
    assert_eq!(r.warnings[1], format!("/fixture/bin/app: {MAX_ENTRIES} entries not read, past the {MAX_NAME_BYTES}-byte harvest name limit"));
    assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);
    // A real bundle is charged its names and nothing else.
    let d = GResourceBuilder::new().file("/org/example/a.ui", b"<interface/>").file("/org/example/b.png", b"x").build();
    let (work, r) = named(&d);
    assert_eq!(r.docs.len(), 1);
    assert_eq!(work, r.name_bytes);
    assert_eq!(r.name_bytes, Gvdb::open(&d).unwrap().entries().iter().map(|(k, _)| k.len()).sum::<usize>());
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

/// H1-25: names that fill the budget exactly. The first section builds
/// all its names (exactly [`MAX_NAME_BYTES`]); the second builds none, not
/// even one past the limit, and is reported under the limit.
#[test]
fn h1_25_names_that_fill_the_budget_exactly_stop_the_harvest() {
    let bundle = shared_key(MAX_ENTRIES, MAX_KEY_LEN, b".png");
    let elf = ElfBuilder::new().section(".gresource.0", &bundle).section(".gresource.1", &bundle).build();
    let (work, r) = named(&elf);
    assert_eq!(work, MAX_NAME_BYTES);
    assert_eq!(r.name_bytes, MAX_NAME_BYTES);
    let limit = format!("/fixture/bin/app: {MAX_ENTRIES} entries not read, past the {MAX_NAME_BYTES}-byte harvest name limit");
    assert_eq!(r.warnings.last(), Some(&limit), "{:?}", r.warnings);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
}

/// H1-23: a name that is not UTF-8 is built before it is rejected, so it
/// is charged too (unchecked, three sections built 3x the limit). The
/// first section fits under the limit; the second runs it out.
#[test]
fn h1_23_non_utf8_entry_names_are_charged_to_the_harvest() {
    let key_len = MAX_KEY_LEN - 3;
    let bundle = shared_key(MAX_ENTRIES, key_len, b".ui\xff");
    let mut b = ElfBuilder::new();
    for i in 0..3 {
        b = b.section(&format!(".gresource.{i}"), &bundle);
    }
    let (work, r) = named(&b.build());
    assert!(work <= MAX_NAME_BYTES + MAX_KEY_LEN, "built {work} name bytes");
    assert_eq!(work, r.name_bytes);
    assert!(work >= MAX_NAME_BYTES, "the budget is used up, not refused early: {work}");
    assert!(r.docs.is_empty());
    // The second section looks at (and rejects) the few names the budget
    // has left; only the rest are past the limit (H1-26).
    let last = (MAX_NAME_BYTES - MAX_ENTRIES * key_len).div_ceil(key_len);
    let want = [rejected(MAX_ENTRIES), rejected(last), past_limit(MAX_ENTRIES - last), past_limit(MAX_ENTRIES)];
    assert_eq!(r.warnings, want);
    // One bad name among good ones is charged, and the good ones are read.
    let mut d = GResourceBuilder::new().file("/org/example/a.ui", b"<interface/>").file("/org/example/b.png", b"x").build();
    let at = d.windows(5).position(|w| w == b"b.png").unwrap();
    d[at + 4] = 0xff;
    let (work, r) = named(&d);
    assert_eq!(r.docs.len(), 1);
    assert_eq!(work, r.name_bytes);
    let good: usize = Gvdb::open(&d).unwrap().entries().iter().map(|(k, _)| k.len()).sum();
    assert_eq!(r.name_bytes, good + "/org/example/b.png".len());
    assert_eq!(r.warnings, [rejected(1)]);
}

/// H1-26: entries whose names were built and charged, then rejected (here
/// not UTF-8), are not reported as past the name limit, even when they
/// fill it exactly; only entries never looked at are.
#[test]
fn h1_26_rejected_entries_are_not_reported_past_the_name_limit() {
    let bundle = shared_key(MAX_ENTRIES, MAX_KEY_LEN, b".ui\xff");
    let elf = ElfBuilder::new().section(".gresource.0", &bundle).section(".gresource.1", &bundle).build();
    let (work, r) = named(&elf);
    assert_eq!(work, MAX_NAME_BYTES);
    assert_eq!(r.name_bytes, MAX_NAME_BYTES);
    assert_eq!(r.warnings, [rejected(MAX_ENTRIES), past_limit(MAX_ENTRIES)]);
    // Under the entry cap: 3 bad names first, then good ones past the cap.
    let n = MAX_ENTRIES + 500;
    let key_at = table_tail(n) as u32;
    let key = |i| if i < 3 { (key_at + 4, 2) } else { (key_at, 4) };
    let items: Vec<[u8; 24]> = (0..n).map(|i| item(u32::MAX, key(i), b'v', (0, 0))).collect();
    let r = run(&gvdb_with(&items, b"a.uib\xff"));
    let cap = format!("/fixture/bin/app: {} entries not read, past {MAX_ENTRIES} entries", 500 - 3);
    assert_eq!(r.warnings[..2], [rejected(3), cap]);
}

/// H1-5, probe 8: the duplicate-attribute check is quadratic per element
/// (40,000 attributes took 0.75 s); elements may have at most 256.
#[test]
fn h1_5_attributes_per_element_are_capped() {
    let tag = |n: usize| {
        let attrs: String = (0..n).map(|i| format!(" a{i}=\"\"")).collect();
        format!("<interface><object{attrs}/></interface>")
    };
    let root = xml::parse(&tag(xml::MAX_ATTRS)).unwrap();
    assert_eq!(root.elements().next().unwrap().attrs.len(), xml::MAX_ATTRS);
    assert_eq!(xml::parse(&tag(xml::MAX_ATTRS + 1)).unwrap_err().message, "too many attributes");
    assert_eq!(xml::parse(&tag(40_000)).unwrap_err().message, "too many attributes");
}
