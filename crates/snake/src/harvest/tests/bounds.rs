//! Bounds on hostile input (the H1 review's probes): small malformed
//! files must not cost memory or work far beyond their size. Sizes are
//! asserted by counting what the readers return or keep, not by timing.

use super::support::hostile::*;
use super::support::{ElfBuilder, GResourceBuilder};
use crate::harvest::elf;
use crate::harvest::{harvest_fresh, read_capped, HarvestEnv, MAX_BINARY};
use crate::harvest::gvdb::{Gvdb, MAX_ENTRIES, MAX_KEY_DEPTH, MAX_KEY_LEN};
use crate::harvest::external::{bundles, MAX_BUNDLES, MAX_CANDIDATES, MAX_LISTED};
use crate::harvest::external::gresource_paths;
use crate::harvest::scan::{scan, ScanDirs, ScanResult, MAX_DECODED_TOTAL, MAX_DOCS, MAX_WARNINGS};
use std::path::Path;

fn run(data: &[u8]) -> ScanResult {
    scan(Path::new("/fixture/bin/app"), data, None, &ScanDirs::default())
}

fn name_bytes(db: &Gvdb<'_>) -> usize {
    db.entries().iter().map(|(k, _)| k.len()).sum::<usize>() + db.names().iter().map(String::len).sum::<usize>()
}

/// H1-1, probe 1: 60 items in a parent chain sharing one 64 KiB key held
/// 120 MB of names before; every full key is now over the limit.
#[test]
fn h1_1_a_shared_long_key_in_a_parent_chain_builds_no_names() {
    let d = parent_chain(60, 65_535);
    let db = Gvdb::open(&d).unwrap();
    assert_eq!(db.value_items(), 60);
    assert_eq!(name_bytes(&db), 0);
    let r = run(&d);
    assert!(r.docs.is_empty());
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
    assert_eq!(r.warnings[0], "/fixture/bin/app: 60 entries skipped (a key too long, too deep, cyclic or not UTF-8)");
    assert!(r.warnings.iter().map(String::len).sum::<usize>() < 1024);
}

#[test]
fn h1_1_full_keys_are_capped_in_length_and_depth() {
    let at_limit = parent_chain(1, MAX_KEY_LEN);
    assert_eq!(Gvdb::open(&at_limit).unwrap().entries().len(), 1);
    let over = parent_chain(1, MAX_KEY_LEN + 1);
    assert!(Gvdb::open(&over).unwrap().entries().is_empty());
    // Short keys: the chain's depth, not the length, is the limit. Item i
    // has i + 1 links, so exactly the first MAX_KEY_DEPTH items are named.
    let deep = parent_chain(200, 4);
    let db = Gvdb::open(&deep).unwrap();
    let e = db.entries();
    assert_eq!(e.len(), MAX_KEY_DEPTH);
    assert!(e.iter().all(|(k, _)| k.len() <= MAX_KEY_DEPTH * 4));
    assert!(name_bytes(&db) <= 2 * MAX_KEY_DEPTH * MAX_KEY_DEPTH * 4);
}

#[test]
fn h1_1_entries_per_bundle_are_capped() {
    let n = MAX_ENTRIES + 500;
    let key_at = table_tail(n) as u32;
    let items: Vec<[u8; 24]> = (0..n).map(|_| item(u32::MAX, (key_at, 4), b'v', (0, 0))).collect();
    let d = gvdb_with(&items, b"a.ui");
    let db = Gvdb::open(&d).unwrap();
    assert_eq!(db.value_items(), n);
    assert_eq!(db.entries().len(), MAX_ENTRIES);
    assert_eq!(db.names().len(), MAX_ENTRIES);
    let r = run(&d);
    assert_eq!(r.warnings[0], format!("/fixture/bin/app: 500 entries not read, past {MAX_ENTRIES} entries"));
}

const MIB: usize = 1024 * 1024;

/// H1-2, probe 2: eight entries sharing one 16 MiB zlib bomb kept 128 MiB
/// of documents from a 16 KB file; the shared value is decoded once.
#[test]
fn h1_2_a_shared_value_is_decoded_once() {
    let d = shared_value(8, 16 * MIB);
    let r = run(&d);
    assert_eq!(r.docs.len(), 1);
    assert_eq!(r.decoded_bytes, 16 * MIB);
    assert_eq!(r.docs.iter().map(|x| x.text.len()).sum::<usize>(), 16 * MIB);
    assert_eq!(r.warnings.iter().filter(|w| w.contains("same data as an earlier entry")).count(), 7);
}

fn big_entries(prefix: &str, n: usize, size: usize) -> Vec<u8> {
    let mut b = GResourceBuilder::new();
    for i in 0..n {
        let mut text = vec![b' '; size];
        text[0] = b'a' + i as u8; // distinct values
        b = b.compressed(&format!("/{prefix}/{i}.ui"), &text);
    }
    b.build()
}

#[test]
fn h1_2_decoded_bytes_are_capped_per_bundle_and_per_harvest() {
    // One bundle: 6 + 6 MiB fit in 16 MiB, the third does not.
    let r = run(&big_entries("a", 3, 6 * MIB));
    assert_eq!((r.docs.len(), r.decoded_bytes), (2, 12 * MIB));
    assert!(r.warnings.iter().any(|w| w.contains("bundle limit")), "{:?}", r.warnings);
    // Three sections of 12 MiB: the third passes the 32 MiB harvest limit.
    let data = ElfBuilder::new()
        .section(".gresource.a", &big_entries("a", 1, 12 * MIB))
        .section(".gresource.b", &big_entries("b", 1, 12 * MIB))
        .section(".gresource.c", &big_entries("c", 1, 12 * MIB))
        .build();
    let r = run(&data);
    assert_eq!((r.docs.len(), r.decoded_bytes), (2, 24 * MIB));
    assert!(r.decoded_bytes <= MAX_DECODED_TOTAL);
    assert!(r.warnings.iter().any(|w| w.contains("harvest limit")), "{:?}", r.warnings);
}

#[test]
fn h1_2_documents_and_warnings_are_capped() {
    let data = "<interface></interface>\n".repeat(MAX_DOCS + 100);
    let r = run(data.as_bytes());
    assert_eq!(r.docs.len(), MAX_DOCS);
    assert_eq!(r.warnings.len(), 100, "one per skipped document");
    let r = run(&shared_value(MAX_WARNINGS + 50, 16));
    assert_eq!(r.docs.len(), 1);
    assert_eq!(r.warnings.len(), MAX_WARNINGS + 1);
    assert_eq!(r.warnings.last().unwrap(), "49 more warnings not shown");
}

/// A byte source that counts what it hands out.
struct Counting<'a>(&'a [u8], std::cell::Cell<usize>);

impl elf::ByteSource for Counting<'_> {
    fn read_at(&self, off: u64, len: usize) -> Option<std::borrow::Cow<'_, [u8]>> {
        let got = (&self.0).read_at(off, len)?;
        self.1.set(self.1.get() + got.len());
        Some(std::borrow::Cow::Owned(got.into_owned()))
    }
}

/// H1-3, probes 6 and 7: 100 section names and 100 `DT_NEEDED` entries
/// into one 1 MiB table without a NUL held 100 MiB each.
#[test]
fn h1_3_names_without_a_nul_are_not_copied() {
    let d = long_names_elf(100, MIB, 100);
    let s: &[u8] = &d;
    let secs = elf::sections(&s).unwrap();
    assert_eq!(secs.len(), 100);
    assert_eq!(secs.iter().map(|x| x.name.len()).sum::<usize>(), 0);
    let (needed, runpath) = elf::dynamic_deps(&s, &secs);
    assert!(needed.is_empty() && runpath.is_empty(), "{}", needed.len());
}

#[test]
fn h1_3_name_and_entry_limits() {
    let at = "s".repeat(elf::MAX_SECTION_NAME);
    let over = "t".repeat(elf::MAX_SECTION_NAME + 1);
    let soname_ok = format!("lib{}.so", "x".repeat(elf::MAX_DYN_STRING - 6));
    let soname_long = format!("lib{}.so", "y".repeat(elf::MAX_DYN_STRING - 5));
    let mut b = ElfBuilder::new().section(&at, b"1").section(&over, b"2").needed(&soname_ok).needed(&soname_long);
    for i in 0..elf::MAX_NEEDED + 20 {
        b = b.needed(&format!("lib{i}.so"));
    }
    let rp: Vec<String> = (0..elf::MAX_RUNPATHS + 10).map(|i| format!("/r{i}")).collect();
    let d = b.runpath(&rp.join(":")).build();
    let s: &[u8] = &d;
    let secs = elf::sections(&s).unwrap();
    let names: Vec<&str> = secs.iter().map(|x| x.name.as_str()).collect();
    assert!(names.contains(&at.as_str()));
    assert!(!names.iter().any(|n| n.starts_with('t')), "an over-long name reads as empty");
    let (needed, runpath) = elf::dynamic_deps(&s, &secs);
    assert_eq!(needed.len(), elf::MAX_NEEDED);
    assert_eq!(needed[0], soname_ok);
    assert_eq!(needed[1], "lib0.so", "the over-long soname is skipped");
    assert_eq!(runpath.len(), elf::MAX_RUNPATHS);
    assert_eq!(runpath[0], "/r0");
    let too_many = long_names_elf(elf::MAX_SECTIONS as usize + 1, 16, 0);
    assert_eq!(elf::sections(&&too_many[..]).unwrap_err().0, "too many sections");
}

/// What `cache::identify` reads (section headers, names, notes) stays
/// small for any file: 4096 note sections over one 1 MiB table.
#[test]
fn h1_3_identify_reads_a_bounded_amount() {
    let n = elf::MAX_SECTIONS as usize;
    let mut d = long_names_elf(n, MIB, 0);
    let shoff = u64::from_le_bytes(d[0x28..0x30].try_into().unwrap()) as usize;
    for i in 2..n {
        d[shoff + i * 64 + 4..shoff + i * 64 + 8].copy_from_slice(&7u32.to_le_bytes());
        d[shoff + i * 64 + 32..shoff + i * 64 + 40].copy_from_slice(&(MIB as u64).to_le_bytes());
    }
    let src = Counting(&d, Default::default());
    let secs = elf::sections(&src).unwrap();
    assert_eq!(elf::build_id(&src, &secs), None);
    let read = src.1.get();
    assert!(read <= 2 * MIB, "read {read} bytes");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("hostile");
    std::fs::write(&file, &d).unwrap();
    let id = crate::harvest::cache::identify(&file).unwrap();
    assert_eq!((id.size, id.build_id), (d.len() as u64, None));
}

/// H1-6: the binary is read whole, so its size is capped.
#[test]
fn h1_6_binaries_are_read_up_to_a_size_cap() {
    let dir = tempfile::tempdir().unwrap();
    let small = dir.path().join("small");
    std::fs::write(&small, b"0123456789").unwrap();
    assert_eq!(read_capped(&small, 10).unwrap().as_deref(), Some(&b"0123456789"[..]));
    assert_eq!(read_capped(&small, 9).unwrap(), None);
    assert!(read_capped(&dir.path().join("missing"), 9).is_err());
    // A sparse file one byte over the cap: not read, a warning instead.
    let big = dir.path().join("big");
    std::fs::File::create(&big).unwrap().set_len(MAX_BINARY + 1).unwrap();
    let draft = harvest_fresh(&big, None, &HarvestEnv::default()).unwrap();
    assert_eq!(draft.identity.size, MAX_BINARY + 1);
    assert!(draft.menus.is_empty() && draft.sources.is_empty());
    assert_eq!(draft.warnings.len(), 1);
    assert!(draft.warnings[0].contains("larger than 256 MiB, not scanned"), "{}", draft.warnings[0]);
}

#[test]
fn h1_6_external_bundles_per_harvest_are_capped() {
    let dir = tempfile::tempdir().unwrap();
    let share = dir.path().join("share");
    std::fs::create_dir_all(share.join("app")).unwrap();
    for i in 0..MAX_BUNDLES + 4 {
        let b = GResourceBuilder::new().file(&format!("/b/{i}.ui"), b"<interface/>").build();
        std::fs::write(share.join(format!("app/{i:02}.gresource")), b).unwrap();
    }
    let dirs = ScanDirs { lib_dirs: vec![], data_dirs: vec![share] };
    let r = scan(&dir.path().join("bin/app"), b"", None, &dirs);
    assert_eq!((r.docs.len(), r.files.len()), (MAX_BUNDLES, MAX_BUNDLES));
    assert_eq!(r.warnings, [format!("{} external bundles found, only the first {MAX_BUNDLES} read", MAX_BUNDLES + 4)]);
    let named: String = (0..MAX_CANDIDATES + 50).map(|i| format!("/x/{i}.gresource\0")).collect();
    assert_eq!(gresource_paths(named.as_bytes()).len(), MAX_CANDIDATES);
}

/// H1-18: a bundle among many other files is found, and the listing cap
/// applies to bundles after sorting, not to raw readdir order. (Each
/// bundle is written first, so it comes last in tmpfs's readdir order.)
#[test]
fn h1_18_external_listings_filter_then_sort_then_cap() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("share/app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.gresource"), b"").unwrap();
    for i in 0..MAX_CANDIDATES + 100 {
        std::fs::write(app.join(format!("icon{i}.png")), b"").unwrap();
    }
    let found = |d: &Path| bundles(&d.join("bin/app"), b"", None, &[d.join("share")]);
    assert_eq!(found(dir.path()), [app.join("app.gresource")]);
    // More bundles than the cap: the first MAX_CANDIDATES by name.
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("share/app");
    std::fs::create_dir_all(&app).unwrap();
    for i in 0..MAX_CANDIDATES + 44 {
        std::fs::write(app.join(format!("{i:03}.gresource")), b"").unwrap();
    }
    std::fs::create_dir(app.join("000.gresource.d.gresource")).unwrap(); // a directory, not a bundle
    let want: Vec<_> = (0..MAX_CANDIDATES).map(|i| app.join(format!("{i:03}.gresource"))).collect();
    assert_eq!(found(dir.path()), want);
    // Entries past the first MAX_LISTED in readdir order are not examined:
    // the bundle is found exactly when it is among them.
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("share/app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.gresource"), b"").unwrap();
    for i in 0..MAX_LISTED {
        std::fs::write(app.join(format!("{i}")), b"").unwrap();
    }
    let order: Vec<_> = std::fs::read_dir(&app).unwrap().map(|e| e.unwrap().file_name()).collect();
    let at = order.iter().position(|n| n == "app.gresource").unwrap();
    assert_eq!(found(dir.path()).len(), usize::from(at < MAX_LISTED), "bundle at readdir position {at}");
}
