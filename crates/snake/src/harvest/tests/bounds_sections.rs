//! H1-20: `.gresource*` sections the per-file or per-harvest caps skip
//! are covered, so the embedded-blob scan does not decode them anyway.
//! A section skipped for a bad header stays open to the blob scan.

use super::support::hostile::set_section;
use super::support::{ElfBuilder, GResourceBuilder};
use crate::harvest::elf;
use crate::harvest::model::ResourceOrigin;
use crate::harvest::scan::*;
use std::path::Path;

const MIB: usize = 1024 * 1024;

fn run(data: &[u8]) -> ScanResult {
    scan(Path::new("/fixture/bin/app"), data, None, &ScanDirs::default())
}

fn count(r: &ScanResult, needle: &str) -> usize {
    r.warnings.iter().filter(|w| w.contains(needle)).count()
}

fn blobs(r: &ScanResult) -> usize {
    r.docs.iter().filter(|d| matches!(d.provenance.origin, ResourceOrigin::EmbeddedBlob { .. })).count()
}

fn ui_bundle(name: &str) -> Vec<u8> {
    GResourceBuilder::new().file(&format!("/{name}.ui"), b"<interface/>").build()
}

#[test]
fn h1_20_sections_past_the_per_file_cap_are_not_read_as_blobs() {
    let mut b = ElfBuilder::new();
    for i in 0..MAX_SECTIONS_PER_FILE + 4 {
        b = b.section(&format!(".gresource.{i:02}"), &ui_bundle(&i.to_string()));
    }
    let r = run(&b.build());
    assert_eq!(r.docs.len(), MAX_SECTIONS_PER_FILE, "{:?}", r.warnings);
    assert_eq!(blobs(&r), 0);
    assert_eq!(count(&r, &format!("over {MAX_SECTIONS_PER_FILE} .gresource sections, the rest not read")), 1);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
}

/// Eight 60 MiB sections at distinct offsets over one region: the first
/// four (zeros, no header) use up the section bytes; a real bundle at the
/// fifth's offset is then skipped as a section and not read as a blob.
#[test]
fn h1_20_sections_past_the_section_bytes_are_not_read_as_blobs() {
    let size = 60 * MIB;
    let mut region = vec![0u8; size + 64];
    let bundle = ui_bundle("menus");
    region[32..32 + bundle.len()].copy_from_slice(&bundle);
    let mut b = ElfBuilder::new().section(".gresource.0", &region);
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
    assert_eq!(count(&r, "no GVDB header"), 4);
    assert_eq!(count(&r, "section bytes in this harvest"), 4);
    assert!(r.docs.is_empty(), "{:?}", r.docs.iter().map(|d| &d.provenance).collect::<Vec<_>>());
}

/// A section that fails to open is not covered: a bundle inside it is
/// still found by the blob scan.
#[test]
fn h1_20_a_section_with_a_bad_header_is_still_scanned_for_blobs() {
    let mut data = b"notgvdb!".to_vec();
    data.extend_from_slice(&ui_bundle("menus"));
    let r = run(&ElfBuilder::new().section(".gresource", &data).build());
    assert_eq!(count(&r, "no GVDB header"), 1);
    assert_eq!(r.docs.len(), 1);
    assert_eq!(blobs(&r), 1);
}
