//! H1-15: decode work on hostile bundles. Every decode attempt is paid
//! for, whether it fails or not, and sections sharing a bundle read it
//! once. Work is asserted by counting the bytes the decoder produced.

use super::support::hostile::*;
use super::support::{ElfBuilder, GResourceBuilder};
use crate::harvest::counters::DECODED;
use crate::harvest::elf;
use crate::harvest::gresource::declared_size;
use crate::harvest::model::ResourceOrigin;
use crate::harvest::scan::*;
use std::path::Path;

const MIB: usize = 1024 * 1024;

fn run(data: &[u8]) -> ScanResult {
    scan(Path::new("/fixture/bin/app"), data, None, &ScanDirs::default())
}

/// Bytes the decoder produced (copied or inflated, kept or not) for `data`.
fn decoded(data: &[u8]) -> (usize, ScanResult) {
    DECODED.with(|w| w.set(0));
    let r = run(data);
    (DECODED.with(|w| w.get()), r)
}

fn count(r: &ScanResult, needle: &str) -> usize {
    r.warnings.iter().filter(|w| w.contains(needle)).count()
}

/// A compressed entry of `size` bytes that inflates fine but is not UTF-8.
fn not_utf8(size: usize) -> Vec<u8> {
    compressed_value(&vec![0xff; size])
}

/// The same, stored uncompressed.
fn plain_not_utf8(size: usize) -> Vec<u8> {
    let mut v = (size as u32).to_le_bytes().to_vec();
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend(std::iter::repeat_n(0xff, size));
    v.extend_from_slice(b"\0(uuay)");
    v
}

/// A zlib stream cut off at 90%: most of it inflates, then it fails.
fn truncated(size: usize) -> Vec<u8> {
    let data: Vec<u8> = (0..size).map(|i| (i * 7 % 251) as u8).collect();
    let v = compressed_value(&data);
    let stream = &v[8..v.len() - 7];
    let mut t = v[..8 + stream.len() * 9 / 10].to_vec();
    t.extend_from_slice(b"\0(uuay)");
    t
}

/// A full stream whose recorded size is one byte more than it holds.
fn wrong_length(size: usize) -> Vec<u8> {
    let mut v = compressed_value(&vec![b' '; size]);
    v[..4].copy_from_slice(&(size as u32 + 1).to_le_bytes());
    v
}

/// Eight failing 3 MiB entries over distinct values: before H1-15 every
/// one was decoded (24 MiB); failures now count against the 16 MiB bundle
/// budget like successes.
#[test]
fn h1_15_failed_decodes_are_charged_to_the_bundle() {
    let cases = [
        ("not UTF-8", not_utf8(3 * MIB)),
        ("not UTF-8", plain_not_utf8(3 * MIB)),
        ("zlib:", truncated(3 * MIB)),
        ("inflated", wrong_length(3 * MIB)),
    ];
    for (kind, value) in cases {
        let (work, r) = decoded(&distinct_values(8, &[value]));
        assert!(r.docs.is_empty(), "{kind}");
        assert!(work > 2 * MIB && work <= MAX_DECODED_BUNDLE, "{kind}: decoded {work} bytes");
        assert_eq!(count(&r, kind), 5, "{kind}: 5 x 3 MiB fit the bundle budget: {:?}", r.warnings);
        assert_eq!(count(&r, "bundle limit"), 3, "{kind}");
        assert!(r.decode_work <= MAX_DECODE_WORK);
    }
}

/// Eight sections, each a bundle of five failing 3 MiB entries (15 MiB,
/// inside the bundle budget): 120 MiB of inflate before H1-15.
#[test]
fn h1_15_failed_decodes_are_charged_to_the_harvest() {
    let bundle = distinct_values(5, &[not_utf8(3 * MIB)]);
    let mut b = ElfBuilder::new();
    for i in 0..8 {
        b = b.section(&format!(".gresource.{i}"), &bundle);
    }
    let (work, r) = decoded(&b.build());
    assert!(r.docs.is_empty());
    assert!(work <= MAX_DECODE_WORK, "decoded {work} bytes");
    assert!(work >= MAX_DECODE_WORK - 4 * MIB, "the budget is used up, not refused early: {work}");
    assert!(r.decode_work <= MAX_DECODE_WORK);
    assert!(count(&r, "harvest decode limit") > 0, "{:?}", r.warnings);
}

/// A zlib stream of `len` bytes that inflates to nothing: empty stored
/// blocks, declared as `size` bytes. Inflating it walks all its input.
fn empty_blocks(size: u32, len: usize) -> Vec<u8> {
    let mut v = size.to_le_bytes().to_vec();
    v.extend_from_slice(&1u32.to_le_bytes());
    v.extend_from_slice(&[0x78, 0x01]);
    v.extend([0u8, 0, 0, 0xff, 0xff].repeat((len - 15) / 5));
    v.extend_from_slice(&[1, 0, 0, 0xff, 0xff, 0, 0, 0, 1]);
    v.extend_from_slice(b"\0(uuay)");
    v
}

/// The same, stored: `size` bytes followed by `len` bytes never copied.
fn plain_padded(size: u32, len: usize) -> Vec<u8> {
    let mut v = size.to_le_bytes().to_vec();
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend(std::iter::repeat_n(b'x', len));
    v.extend_from_slice(b"\0(uuay)");
    v
}

/// H1-21: entries declaring 0 or 1 bytes over 3 MiB values. Their output
/// charges nothing, so only the input half of the charge stops them.
#[test]
fn h1_21_input_bytes_are_charged_to_the_harvest() {
    let values = [empty_blocks(0, 3 * MIB), plain_padded(1, 3 * MIB), empty_blocks(1, 3 * MIB), plain_padded(0, 3 * MIB)];
    let n = 32;
    let (work, r) = decoded(&distinct_values(n, &values));
    assert!(work <= n, "almost nothing is produced: {work}");
    assert!(r.decode_work <= MAX_DECODE_WORK);
    assert!(r.decode_work > MAX_DECODE_WORK - 4 * MIB, "the budget is used up: {}", r.decode_work);
    let skipped = count(&r, "harvest decode limit");
    let tried = n - skipped;
    assert_eq!(tried, MAX_DECODE_WORK / (3 * MIB), "{:?}", r.warnings);
    assert_eq!(skipped, n - tried);
    // The stored entries and the empty stream declared as 0 decode; the
    // one declared as 1 inflates to 0 bytes and fails.
    assert_eq!(count(&r, "inflated 0 bytes, expected 1"), tried / 4 + usize::from(tried % 4 > 2));
}

/// H1-15's probe: entry k's range is the shared value plus k trailing
/// "\0(uuay)" copies. Every range is distinct; the start is one.
#[test]
fn h1_15_ranges_with_one_start_are_decoded_once() {
    let (work, r) = decoded(&extended_ranges(64, &not_utf8(MIB)));
    assert_eq!(work, MIB);
    assert_eq!(count(&r, "not UTF-8"), 1);
    assert_eq!(count(&r, "same data as an earlier entry"), 63);
}

/// H1-15's ELF probe: 31 `.gresource` sections over one bundle.
#[test]
fn h1_15_sections_sharing_a_bundle_are_read_once() {
    let bundle = distinct_values(4, &[not_utf8(MIB)]);
    let mut b = ElfBuilder::new().section(".gresource.0", &bundle);
    for i in 1..31 {
        b = b.section(&format!(".gresource.{i}"), b"");
    }
    let mut d = b.build();
    let secs = elf::sections(&&d[..]).unwrap();
    let first = secs.iter().find(|s| s.name == ".gresource.0").unwrap().clone();
    for (i, _) in secs.iter().enumerate().filter(|(_, s)| s.name.starts_with(".gresource.")) {
        set_section(&mut d, i, first.offset, first.size);
    }
    let (work, r) = decoded(&d);
    assert_eq!(work, 4 * MIB, "one bundle's worth");
    assert_eq!(count(&r, "same offset and size as an earlier section, skipped"), 30);
    assert_eq!(count(&r, "not UTF-8"), 4);
}

#[test]
fn h1_15_sections_per_file_are_capped() {
    let mut b = ElfBuilder::new();
    for i in 0..MAX_SECTIONS_PER_FILE + 4 {
        let bundle = GResourceBuilder::new().file(&format!("/{i}.ui"), b"<interface/>").build();
        b = b.section(&format!(".gresource.{i:02}"), &bundle);
    }
    let r = run(&b.build());
    let from_sections = r.docs.iter().filter(|d| matches!(d.provenance.origin, ResourceOrigin::ElfSection { .. }));
    assert_eq!(from_sections.count(), MAX_SECTIONS_PER_FILE);
    assert_eq!(count(&r, &format!("over {MAX_SECTIONS_PER_FILE} .gresource sections, the rest not read")), 1);
}

/// Sections at distinct offsets, each 60 MiB, over one 60 MiB region:
/// only 256 MiB of section bytes are read or opened per harvest.
#[test]
fn h1_15_section_bytes_per_harvest_are_capped() {
    let size = 60 * MIB;
    let mut b = ElfBuilder::new().section(".gresource.0", &vec![0u8; size + 64]);
    for i in 1..8 {
        b = b.section(&format!(".gresource.{i}"), b"");
    }
    let mut d = b.build();
    let secs = elf::sections(&&d[..]).unwrap();
    let base = secs.iter().find(|s| s.name == ".gresource.0").unwrap().offset;
    for (k, (i, _)) in secs.iter().enumerate().filter(|(_, s)| s.name.starts_with(".gresource.")).enumerate() {
        set_section(&mut d, i, base + 8 * k as u64, size as u64);
    }
    let r = run(&d);
    assert_eq!(r.section_bytes, 4 * size as u64);
    assert_eq!(count(&r, "section bytes in this harvest"), 4);
    assert_eq!(count(&r, "no GVDB header"), 4);
}

/// The type check looks at the value's end only; the messages are kept.
#[test]
fn value_types_are_checked_at_the_end() {
    let mut v = 3u32.to_le_bytes().to_vec();
    v.extend_from_slice(&[0, 0, 0, 0, b'a', b'b', b'c', 0]);
    v.extend_from_slice(b"(uuay)");
    assert_eq!(declared_size(&v), Ok(3));
    let s = |v: &[u8]| declared_size(v).unwrap_err().0;
    assert_eq!(s(&v[..v.len() - 1]), "value type \"(uuay\" is not (uuay)");
    assert_eq!(s(&[0x61; 100]), "value has no type");
    assert_eq!(s(b"\0\0\0\0\0\0\0\0\0(s)"), "value type \"(s)\" is not (uuay)");
    assert_eq!(s(b"\0(uuay)"), "value too short");
}
