use super::support::ElfBuilder;
use crate::harvest::elf::{self, ByteSource, FileSource};
use crate::harvest::libs::{self, is_system_lib};


#[test]
fn reads_sections_build_id_and_dynamic_entries() {
    let data = ElfBuilder::new()
        .section(".text", b"code")
        .section(".gresource.app", b"GVariant...")
        .nobits(".bss", 64)
        .build_id(&[0xde, 0xad, 0xbe, 0xef, 0x01])
        .needed("libapp-private.so.1")
        .needed("libgtk-4.so.1")
        .runpath("$ORIGIN/../lib/app:/opt/app/lib")
        .build();
    let d: &[u8] = &data;
    let s: &dyn ByteSource = &d;
    let secs = elf::sections(s).unwrap();
    let names: Vec<&str> = secs.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["", ".text", ".gresource.app", ".bss", ".note.gnu.build-id", ".dynstr", ".dynamic", ".shstrtab"]);
    let gres = &secs[2];
    assert_eq!(&*elf::section_data(s, gres).unwrap(), b"GVariant...");
    assert!(elf::section_data(s, &secs[3]).is_none(), "NOBITS has no data");
    assert_eq!(elf::build_id(s, &secs).as_deref(), Some("deadbeef01"));
    let (needed, runpath) = elf::dynamic_deps(s, &secs);
    assert_eq!(needed, ["libapp-private.so.1", "libgtk-4.so.1"]);
    assert_eq!(runpath, ["$ORIGIN/../lib/app", "/opt/app/lib"]);
}

/// One ELF note: namesz, descsz, type, padded name, padded desc.
fn note(name: &[u8], ntype: u32, desc: &[u8]) -> Vec<u8> {
    let mut n = (name.len() as u32).to_le_bytes().to_vec();
    n.extend_from_slice(&(desc.len() as u32).to_le_bytes());
    n.extend_from_slice(&ntype.to_le_bytes());
    for part in [name, desc] {
        n.extend_from_slice(part);
        while !n.len().is_multiple_of(4) {
            n.push(0);
        }
    }
    n
}

#[test]
fn only_the_gnu_build_id_note_counts() {
    // An ABI tag (type 1), a type-3 note from another vendor, then the
    // build-id, in one note section; a malformed note section before it.
    let mut notes = note(b"GNU\0", 1, &[0, 0, 0, 0, 3, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
    notes.extend(note(b"XYZ\0", 3, &[0xee; 8]));
    notes.extend(note(b"GNU\0", 3, &[0x12, 0x34]));
    let data = ElfBuilder::new()
        .note_section(".note.bad", &[0xff; 12])
        .note_section(".note.mixed", &notes)
        .build();
    let secs = elf::sections(&&data[..]).unwrap();
    assert_eq!(elf::build_id(&&data[..], &secs).as_deref(), Some("1234"));
    let only_others = ElfBuilder::new().note_section(".note.ABI-tag", &note(b"GNU\0", 1, &[0; 16])).build();
    let secs = elf::sections(&&only_others[..]).unwrap();
    assert_eq!(elf::build_id(&&only_others[..], &secs), None);
}

#[test]
fn file_source_reads_the_same_as_memory() {
    let dir = tempfile::tempdir().unwrap();
    let data = ElfBuilder::new().section(".gresource.x", b"payload").build_id(&[1, 2, 3]).build();
    let p = dir.path().join("bin");
    std::fs::write(&p, &data).unwrap();
    let f = FileSource::open(&p).unwrap();
    let secs = elf::sections(&f).unwrap();
    assert_eq!(secs, elf::sections(&&data[..]).unwrap());
    assert_eq!(elf::build_id(&f, &secs).as_deref(), Some("010203"));
    assert!(f.read_at(data.len() as u64 - 2, 4).is_none(), "read past the end");
    assert!(f.read_at(u64::MAX, 4).is_none());
}

#[test]
fn an_elf_without_extras_has_no_build_id_or_deps() {
    let data = ElfBuilder::new().section(".text", b"x").build();
    let secs = elf::sections(&&data[..]).unwrap();
    assert_eq!(elf::build_id(&&data[..], &secs), None);
    assert_eq!(elf::dynamic_deps(&&data[..], &secs), (vec![], vec![]));
}

#[test]
fn rejects_non_elf_and_foreign_elf() {
    assert_eq!(elf::sections(&&b""[..]).unwrap_err().0, "file too short for an ELF header");
    assert_eq!(elf::sections(&&[b'#'; 80][..]).unwrap_err().0, "not an ELF file");
    let mut be = ElfBuilder::new().build();
    be[5] = 2;
    assert_eq!(elf::sections(&&be[..]).unwrap_err().0, "not little-endian ELF64");
    let mut e32 = ElfBuilder::new().build();
    e32[4] = 1;
    assert!(elf::sections(&&e32[..]).is_err());
    let mut bad_ent = ElfBuilder::new().build();
    bad_ent[0x3a] = 40;
    assert_eq!(elf::sections(&&bad_ent[..]).unwrap_err().0, "unexpected section header size");
    let mut no_sections = ElfBuilder::new().build();
    no_sections[0x28..0x30].copy_from_slice(&0u64.to_le_bytes());
    assert_eq!(elf::sections(&&no_sections[..]).unwrap(), vec![]);
}

#[test]
fn truncated_and_corrupt_elf_never_panics() {
    let data = ElfBuilder::new()
        .section(".gresource.a", b"zz")
        .build_id(&[9; 20])
        .needed("libx.so")
        .runpath("/r")
        .build();
    for cut in 0..data.len() {
        let d = &data[..cut];
        if let Ok(secs) = elf::sections(&d) {
            let _ = elf::build_id(&d, &secs);
            let _ = elf::dynamic_deps(&d, &secs);
        }
    }
    for i in 0..data.len() {
        let mut d = data.clone();
        d[i] ^= 0xff;
        if let Ok(secs) = elf::sections(&&d[..]) {
            let _ = elf::build_id(&&d[..], &secs);
            let _ = elf::dynamic_deps(&&d[..], &secs);
            for s in &secs {
                let _ = elf::section_data(&&d[..], s);
            }
        }
    }
}

#[test]
fn c_str_handles_out_of_range_and_missing_nul() {
    assert_eq!(elf::c_str(b"ab\0cd\0", 0, 9).as_deref(), Some("ab"));
    assert_eq!(elf::c_str(b"ab\0cd\0", 3, 9).as_deref(), Some("cd"));
    assert_eq!(elf::c_str(b"ab\0cd\0", 3, 2).as_deref(), Some("cd"), "max counts the string, not its NUL");
    assert_eq!(elf::c_str(b"ab\0cd\0", 3, 1), None, "too long");
    assert_eq!(elf::c_str(b"ab\0cd", 3, 9), None, "no NUL");
    assert_eq!(elf::c_str(b"ab", 9, 9), None, "out of range");
}

#[test]
fn system_libraries_are_skipped_and_private_ones_kept() {
    for sys in ["libgtk-4.so.1", "libadwaita-1.so.0", "libglib-2.0.so.0", "libc.so.6", "libm.so.6",
        "ld-linux-aarch64.so.1", "libgtksourceview-5.so.0", "libspelling-1.so.2", "libz.so.1", "/usr/lib/libgio-2.0.so",
        "libibus-1.0.so.5"] {
        assert!(is_system_lib(sys), "{sys}");
    }
    for app in ["libppsview-4.0.so.5", "libppsdocument-4.0.so.6", "libnautilus-extension.so.4", "libcalls.so", "libmyapp.so"] {
        assert!(!is_system_lib(app), "{app}");
    }
}

#[test]
fn private_libraries_resolve_through_runpath_origin_and_lib_dirs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = root.join("app/bin/app");
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("app/lib")).unwrap();
    std::fs::create_dir_all(root.join("syslib")).unwrap();
    // libone (via $ORIGIN) needs libtwo (in lib dirs), which needs libthree,
    // which needs libfour: depth 3 stops before libfour. Each carries a
    // `.gresource` section, or it would not be kept.
    let lib = |n: &str| ElfBuilder::new().section(".gresource.x", b"").needed(n).build();
    std::fs::write(root.join("app/lib/libone.so"), ElfBuilder::new().section(".gresource.x", b"").needed("libtwo.so").needed("libgtk-4.so.1").build()).unwrap();
    std::fs::write(root.join("syslib/libtwo.so"), lib("libthree.so")).unwrap();
    std::fs::write(root.join("syslib/libthree.so"), lib("libfour.so")).unwrap();
    std::fs::write(root.join("syslib/libfour.so"), ElfBuilder::new().section(".gresource.x", b"").build()).unwrap();
    std::fs::write(root.join("syslib/libgtk-4.so.1"), ElfBuilder::new().section(".gresource.x", b"").build()).unwrap();
    std::fs::write(root.join("syslib/libnotelf.so"), b"garbage").unwrap();
    let lib_dirs = vec![root.join("syslib")];
    let found = libs::private_libs(
        &bin,
        None,
        &["libone.so".into(), "libmissing.so".into(), "libnotelf.so".into(), "libone.so".into()],
        &["$ORIGIN/../lib".into()],
        &lib_dirs,
    );
    let names: Vec<String> = found.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["libone.so", "libtwo.so", "libthree.so"]);
    assert_eq!(found[0], root.join("app/bin/../lib/libone.so"));
    let braces = libs::resolve("libone.so", &["${ORIGIN}/../lib".into()], &root.join("app/bin"), &[]);
    assert_eq!(braces, Some(root.join("app/bin/../lib/libone.so")));
    let abs = root.join("syslib/libtwo.so");
    assert_eq!(libs::resolve(abs.to_str().unwrap(), &[], root, &[]), Some(abs));
    assert_eq!(libs::resolve("/nonexistent/libx.so", &[], root, &[]), None);
}

#[test]
fn default_lib_dirs_include_the_multiarch_dir() {
    let dirs = libs::default_lib_dirs();
    let triplet = format!("/usr/lib/{}-linux-gnu", std::env::consts::ARCH);
    assert!(dirs.iter().any(|d| d.to_str() == Some(triplet.as_str())));
}
