//! H1-19: `.gresource*` sections are deduped on offset and size. An empty
//! or short section at the real bundle's offset is opened on its own (and
//! fails), in either section order, so it cannot hide the bundle; in the
//! binary or in an app-private library.

use super::support::hostile::set_section;
use super::support::{ElfBuilder, GResourceBuilder};
use crate::harvest::elf;
use crate::harvest::model::ResourceOrigin;
use crate::harvest::scan::*;
use std::path::{Path, PathBuf};

const REAL: &str = ".gresource.real";
const DECOY: &str = ".gresource.decoy";

/// The decoy section's size, at the real bundle's offset.
#[derive(Debug, Clone, Copy)]
enum Decoy {
    /// Zero bytes: what an ELF gives an empty section before another.
    Empty,
    /// Shorter than a GVDB header.
    Short,
    /// The bundle less its last 8 bytes: the header is there, the data is not.
    Truncated,
}

/// An ELF with the real bundle and a decoy at its offset. `decoy_first`
/// puts the decoy's section header before the real one's.
fn elf_with_decoy(decoy: Decoy, decoy_first: bool) -> Vec<u8> {
    let bundle = GResourceBuilder::new().file("/app/menus.ui", b"<interface/>").build();
    let b = ElfBuilder::new();
    let b = if decoy_first { b.section(DECOY, b"").section(REAL, &bundle) } else { b.section(REAL, &bundle).section(DECOY, b"") };
    let mut d = b.build();
    let secs = elf::sections(&&d[..]).unwrap();
    let real = secs.iter().find(|s| s.name == REAL).unwrap().clone();
    let i = secs.iter().position(|s| s.name == DECOY).unwrap();
    let size = match decoy {
        Decoy::Empty => 0,
        Decoy::Short => 16,
        Decoy::Truncated => real.size - 8,
    };
    set_section(&mut d, i, real.offset, size);
    let secs = elf::sections(&&d[..]).unwrap();
    let got = secs.iter().find(|s| s.name == DECOY).unwrap();
    assert_eq!((got.offset, got.size), (real.offset, size), "decoy placed");
    d
}

/// The bundle's one document comes from `file`'s real section; the decoy
/// gave exactly one warning, its own open error; nothing was skipped as a
/// duplicate.
fn assert_found(r: &ScanResult, file: &Path, case: (Decoy, bool)) {
    let got: Vec<_> = r.docs.iter().map(|d| (d.provenance.file.clone(), d.provenance.origin.clone())).collect();
    let want = ResourceOrigin::ElfSection { section: REAL.into(), resource: "/app/menus.ui".into() };
    assert_eq!(got, [(file.to_path_buf(), want)], "{case:?}: {:?}", r.warnings);
    assert_eq!(r.warnings.len(), 1, "{case:?}: {:?}", r.warnings);
    let w = &r.warnings[0];
    assert!(w.starts_with(&format!("{} {DECOY}: ", file.display())), "{case:?}: {w}");
    assert!(!w.contains("same offset"), "{case:?}: {w}");
}

fn in_binary(decoy: Decoy, decoy_first: bool) {
    let bin = Path::new("/fixture/bin/app");
    let r = scan(bin, &elf_with_decoy(decoy, decoy_first), None, &ScanDirs::default());
    assert_found(&r, bin, (decoy, decoy_first));
}

fn in_library(decoy: Decoy, decoy_first: bool) {
    let dir = tempfile::tempdir().unwrap();
    let libdir = dir.path().join("lib");
    std::fs::create_dir_all(&libdir).unwrap();
    let lib: PathBuf = libdir.join("libappview.so.5");
    std::fs::write(&lib, elf_with_decoy(decoy, decoy_first)).unwrap();
    let bin = ElfBuilder::new().needed("libappview.so.5").build();
    let dirs = ScanDirs { lib_dirs: vec![libdir], data_dirs: vec![] };
    let r = scan(Path::new("/fixture/bin/app"), &bin, None, &dirs);
    assert_eq!(r.files, std::slice::from_ref(&lib));
    assert_found(&r, &lib, (decoy, decoy_first));
}

/// One test per path, decoy and section order.
macro_rules! cases {
    ($($name:ident: $path:ident, $decoy:ident, $first:expr;)*) => {
        $(#[test] fn $name() { $path(Decoy::$decoy, $first) })*
    };
}

cases! {
    h1_19_binary_empty_decoy_first: in_binary, Empty, true;
    h1_19_binary_empty_decoy_second: in_binary, Empty, false;
    h1_19_binary_short_decoy_first: in_binary, Short, true;
    h1_19_binary_short_decoy_second: in_binary, Short, false;
    h1_19_binary_truncated_decoy_first: in_binary, Truncated, true;
    h1_19_binary_truncated_decoy_second: in_binary, Truncated, false;
    h1_19_library_empty_decoy_first: in_library, Empty, true;
    h1_19_library_empty_decoy_second: in_library, Empty, false;
    h1_19_library_short_decoy_first: in_library, Short, true;
    h1_19_library_short_decoy_second: in_library, Short, false;
    h1_19_library_truncated_decoy_first: in_library, Truncated, true;
    h1_19_library_truncated_decoy_second: in_library, Truncated, false;
}

/// Sections with one offset and one size are still read once.
#[test]
fn h1_19_sections_with_one_offset_and_size_are_read_once() {
    let bundle = GResourceBuilder::new().file("/app/menus.ui", b"<interface/>").build();
    let mut d = ElfBuilder::new().section(REAL, &bundle).section(DECOY, b"").build();
    let secs = elf::sections(&&d[..]).unwrap();
    let real = secs.iter().find(|s| s.name == REAL).unwrap().clone();
    let i = secs.iter().position(|s| s.name == DECOY).unwrap();
    set_section(&mut d, i, real.offset, real.size);
    let r = scan(Path::new("/fixture/bin/app"), &d, None, &ScanDirs::default());
    assert_eq!(r.docs.len(), 1, "{:?}", r.warnings);
    assert_eq!(r.warnings, [format!("/fixture/bin/app {DECOY}: same offset and size as an earlier section, skipped")]);
}
