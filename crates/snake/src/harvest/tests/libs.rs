//! H1-8: which app-private libraries the harvester follows.

use super::support::ElfBuilder;
use crate::harvest::libs::{private_libs, MAX_LIBS, MAX_VISITED};
use std::path::{Path, PathBuf};

fn write(path: &Path, bytes: Vec<u8>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn with_res() -> Vec<u8> {
    ElfBuilder::new().section(".gresource.ui", b"").build()
}

fn names(found: &[PathBuf]) -> Vec<String> {
    found.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

/// The Settings case: 48 DT_NEEDED entries, most of them system libraries
/// outside the toolkit list (libwacom, libcups, samba...). None carries a
/// `.gresource` section, so none is kept or counts toward the cap.
#[test]
fn only_libraries_with_a_gresource_section_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let sys = dir.path().join("lib");
    let mut needed = Vec::new();
    for i in 0..40 {
        write(&sys.join(format!("libsys{i}.so")), ElfBuilder::new().section(".rodata", b"x").build());
        needed.push(format!("libsys{i}.so"));
    }
    write(&sys.join("libappui.so"), with_res());
    write(&sys.join("libgtk-4.so.1"), with_res());
    needed.extend(["libappui.so".into(), "libgtk-4.so.1".into()]);
    let found = private_libs(Path::new("/usr/bin/app"), None, &needed, &[], std::slice::from_ref(&sys));
    assert_eq!(names(&found), ["libappui.so"], "toolkit libraries stay skipped");
}

#[test]
fn libraries_opened_while_looking_are_capped() {
    let dir = tempfile::tempdir().unwrap();
    let sys = dir.path().join("lib");
    let mut needed = Vec::new();
    for i in 0..MAX_VISITED {
        write(&sys.join(format!("libsys{i}.so")), ElfBuilder::new().build());
        needed.push(format!("libsys{i}.so"));
    }
    write(&sys.join("liblate.so"), with_res());
    needed.push("liblate.so".into());
    assert!(private_libs(Path::new("/usr/bin/app"), None, &needed, &[], std::slice::from_ref(&sys)).is_empty());
    needed.remove(0);
    let found = private_libs(Path::new("/usr/bin/app"), None, &needed, &[], &[sys]);
    assert_eq!(names(&found), ["liblate.so"]);
}

/// A library under a directory named after the app, or found through the
/// binary's runpath, comes before the cap, ahead of generic ones.
#[test]
fn app_named_and_runpath_libraries_come_first() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (sys, own, rp) = (root.join("lib"), root.join("lib/myapp"), root.join("opt/myapp-libs"));
    let mut needed = Vec::new();
    for i in 0..MAX_LIBS + 5 {
        write(&sys.join(format!("libother{i}.so")), with_res());
        needed.push(format!("libother{i}.so"));
    }
    write(&own.join("libmine.so"), with_res());
    write(&rp.join("librun.so"), with_res());
    needed.extend(["libmine.so".into(), "librun.so".into()]);
    let runpath = [rp.to_string_lossy().into_owned()];
    let found = private_libs(&root.join("bin/myapp"), None, &needed, &runpath, &[sys.clone(), own.clone()]);
    assert_eq!(found.len(), MAX_LIBS);
    assert_eq!(names(&found[..3]), ["libmine.so", "librun.so", "libother0.so"]);
    // The app id names the directory just as well as the binary does.
    let found = private_libs(&root.join("bin/other"), Some("myapp"), &needed, &[], &[sys, own]);
    assert_eq!(names(&found[..2]), ["libmine.so", "libother0.so"]);
}
