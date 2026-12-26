use super::support::{app_elf, write_app, write_exe, ElfBuilder, GResourceBuilder};
use crate::harvest::cache::{self, cache_path, default_cache_dir, identify, CACHE_VERSION};
use crate::harvest::{harvest_app, harvest_binary, AccelFrom, HarvestEnv, HarvestError, MenuEntry};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

struct Fixture {
    dir: tempfile::TempDir,
    env: HarvestEnv,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        write_app(dir.path());
        let env = HarvestEnv {
            data_dirs: vec![dir.path().join("share")],
            path_dirs: vec![dir.path().join("bin")],
            lib_dirs: vec![dir.path().join("lib")],
            cache_dir: Some(dir.path().join("cache")),
        };
        Fixture { dir, env }
    }
    fn bin(&self) -> PathBuf {
        std::fs::canonicalize(self.dir.path().join("bin/exampleapp")).unwrap()
    }
    fn cache_file(&self) -> PathBuf {
        cache_path(self.env.cache_dir.as_ref().unwrap(), &self.bin(), Some("com.example.App"))
    }
}

fn set_mtime(p: &Path, t: SystemTime) {
    std::fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
}

#[test]
fn default_cache_dir_follows_xdg() {
    assert_eq!(default_cache_dir(Some("/x/cache"), Some("/home/u")), Some(PathBuf::from("/x/cache/escapefromny")));
    assert_eq!(default_cache_dir(None, Some("/home/u")), Some(PathBuf::from("/home/u/.cache/escapefromny")));
    assert_eq!(default_cache_dir(Some("relative"), Some("/home/u")), Some(PathBuf::from("/home/u/.cache/escapefromny")));
    assert_eq!(default_cache_dir(None, Some("")), None);
    assert_eq!(default_cache_dir(None, None), None);
}

#[test]
fn cache_paths_are_distinct_per_binary_and_app_id() {
    let d = Path::new("/c");
    let a = cache_path(d, Path::new("/usr/bin/app"), Some("a"));
    assert!(a.starts_with("/c/harvest") && a.extension().unwrap() == "json");
    assert!(a.file_name().unwrap().to_string_lossy().starts_with("usr_bin_app-"));
    assert_ne!(a, cache_path(d, Path::new("/usr/bin/app"), Some("b")));
    assert_ne!(a, cache_path(d, Path::new("/usr/bin/app"), None));
    assert_ne!(a, cache_path(d, Path::new("/usr/bin/app2"), Some("a")));
    let long = cache_path(d, Path::new(&format!("/{}", "x".repeat(500))), None);
    assert!(long.file_name().unwrap().len() < 100);
}

#[test]
fn identity_has_build_id_mtime_and_size() {
    let f = Fixture::new();
    let id = identify(&f.bin()).unwrap();
    assert_eq!(id.build_id.as_deref(), Some("abcdef01"));
    assert_eq!(id.size, std::fs::metadata(f.bin()).unwrap().len());
    let script = f.dir.path().join("bin/script");
    write_exe(&script, b"#!/bin/sh\n");
    assert_eq!(identify(&script).unwrap().build_id, None);
    assert!(identify(&f.dir.path().join("missing")).is_err());
}

#[test]
fn harvest_app_builds_the_draft_and_caches_it() {
    let f = Fixture::new();
    let h = harvest_app("com.example.App", &f.env).unwrap();
    assert!(!h.cached);
    assert_eq!(h.desktop.name.as_deref(), Some("Example"));
    assert_eq!(h.draft.identity.path, f.bin());
    let ids: Vec<&str> = h.draft.menus.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["primary_menu", "context_menu", "image_menu"]);
    assert_eq!(h.draft.shortcuts.len(), 10);
    assert_eq!(h.draft.sources.len(), 3);
    assert!(h.draft.warnings.is_empty(), "{:?}", h.draft.warnings);
    // The draft keeps each item's own attribute only: keys are matched
    // when it is used, with the accelerator table (`crate::accels`).
    let MenuEntry::Section(files) = &h.draft.menus[0].entries[1] else { panic!() };
    let MenuEntry::Item(new) = &files.entries[0] else { panic!() };
    assert_eq!((new.accel.as_deref(), new.accel_from), (Some("<Primary>n"), Some(AccelFrom::MenuAttribute)));
    let MenuEntry::Item(open) = &files.entries[1] else { panic!() };
    assert_eq!((open.accel.as_deref(), open.accel_from), (None, None));
    assert!(f.cache_file().is_file());

    let again = harvest_app("com.example.App", &f.env).unwrap();
    assert!(again.cached);
    assert_eq!(again.draft, h.draft);
}

#[test]
fn a_changed_binary_misses() {
    let f = Fixture::new();
    let first = harvest_binary(&f.bin(), Some("com.example.App"), &f.env).unwrap().0;
    // Same size and build-id, new mtime: stale.
    set_mtime(&f.bin(), SystemTime::now() + Duration::from_secs(3600));
    let (second, cached) = harvest_binary(&f.bin(), Some("com.example.App"), &f.env).unwrap();
    assert!(!cached);
    assert_ne!(second.identity, first.identity);
    assert!(harvest_binary(&f.bin(), Some("com.example.App"), &f.env).unwrap().1);
    // Different build-id, same size, mtime put back: still a miss.
    let t = std::fs::metadata(f.bin()).unwrap().modified().unwrap();
    std::fs::write(f.bin(), app_elf(&[0xab, 0xcd, 0xef, 0x02])).unwrap();
    set_mtime(&f.bin(), t);
    let (third, cached) = harvest_binary(&f.bin(), Some("com.example.App"), &f.env).unwrap();
    assert!(!cached);
    assert_eq!(third.identity.build_id.as_deref(), Some("abcdef02"));
}

#[test]
fn corrupt_or_foreign_cache_files_are_ignored_and_rewritten() {
    let f = Fixture::new();
    let (draft, _) = harvest_binary(&f.bin(), Some("com.example.App"), &f.env).unwrap();
    let good = std::fs::read_to_string(f.cache_file()).unwrap();
    let bad_bodies = [
        String::new(),
        "{not json".into(),
        "[]".into(),
        good.replacen(&format!("\"version\":{CACHE_VERSION}"), "\"version\":999", 1),
        good.replacen("\"app_id\":\"com.example.App\"", "\"app_id\":\"other\"", 1),
        good[..good.len() / 2].to_string(),
    ];
    for body in bad_bodies {
        std::fs::write(f.cache_file(), &body).unwrap();
        let (d, cached) = harvest_binary(&f.bin(), Some("com.example.App"), &f.env).unwrap();
        assert!(!cached, "accepted {body:?}");
        assert_eq!(d, draft);
        assert_eq!(std::fs::read_to_string(f.cache_file()).unwrap(), good, "rewritten");
    }
    std::fs::write(f.cache_file(), [0xffu8, 0xfe, 0]).unwrap();
    assert!(!harvest_binary(&f.bin(), Some("com.example.App"), &f.env).unwrap().1);
}

#[test]
fn a_changed_dependency_misses() {
    let f = Fixture::new();
    let lib = f.dir.path().join("lib/libexample-view.so.1");
    std::fs::create_dir_all(lib.parent().unwrap()).unwrap();
    let view = |label: &str| {
        let ui = format!("<interface><menu id=\"view\"><item><attribute name=\"label\">{label}</attribute></item></menu></interface>");
        ElfBuilder::new().section(".gresource.view", &GResourceBuilder::new().file("/v/view.ui", ui.as_bytes()).build()).build()
    };
    std::fs::write(&lib, view("One")).unwrap();
    let bin = f.dir.path().join("bin/withlib");
    write_exe(&bin, &ElfBuilder::new().needed("libexample-view.so.1").build());
    let (d1, _) = harvest_binary(&bin, None, &f.env).unwrap();
    assert_eq!(d1.dependencies.len(), 1);
    assert!(format!("{:?}", d1.menus).contains("One"));
    assert!(harvest_binary(&bin, None, &f.env).unwrap().1);
    std::fs::write(&lib, view("Two!")).unwrap();
    let (d2, cached) = harvest_binary(&bin, None, &f.env).unwrap();
    assert!(!cached);
    assert!(format!("{:?}", d2.menus).contains("Two!"));
}

#[test]
fn no_cache_dir_means_no_cache_and_an_unwritable_one_is_a_warning() {
    let mut f = Fixture::new();
    f.env.cache_dir = None;
    assert!(!harvest_binary(&f.bin(), None, &f.env).unwrap().1);
    assert!(!harvest_binary(&f.bin(), None, &f.env).unwrap().1);
    let blocker = f.dir.path().join("blocker");
    std::fs::write(&blocker, b"a file, not a directory").unwrap();
    f.env.cache_dir = Some(blocker.clone());
    let (d, cached) = harvest_binary(&f.bin(), None, &f.env).unwrap();
    assert!(!cached);
    assert!(d.warnings.iter().any(|w| w.starts_with("cache not written")), "{:?}", d.warnings);
    assert!(cache::load(&blocker, &d.identity, None).is_none());
}

#[test]
fn harvest_app_errors() {
    let f = Fixture::new();
    assert!(matches!(harvest_app("com.example.Missing", &f.env), Err(HarvestError::DesktopNotFound(_))));
    super::support::write_desktop(f.dir.path(), "com.example.Flat", "[Desktop Entry]\nExec=/usr/bin/flatpak run com.example.Flat\n");
    let e = harvest_app("com.example.Flat", &f.env).unwrap_err();
    assert!(e.to_string().contains("unsupported: flatpak"), "{e}");
    super::support::write_desktop(f.dir.path(), "com.example.Gone", "[Desktop Entry]\nExec=gone-binary\n");
    assert!(harvest_app("com.example.Gone", &f.env).unwrap_err().to_string().contains("binary not found: gone-binary"));
    assert!(harvest_binary(&f.dir.path().join("nope"), None, &f.env).is_err());
}

/// H1-11, probe 10: a menu 100 sections deep was stored but never loaded
/// (serde_json's recursion limit), so it was harvested on every focus.
#[test]
fn a_deeply_nested_menu_round_trips_through_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let doc = format!(
        "\0<interface><menu id=\"deep\">{}<item><attribute name=\"label\">x</attribute></item>{}</menu></interface>\0",
        "<section>".repeat(100),
        "</section>".repeat(100)
    );
    let bin = dir.path().join("bin/deep");
    write_exe(&bin, &ElfBuilder::new().section(".rodata", doc.as_bytes()).build());
    let env = HarvestEnv { cache_dir: Some(dir.path().join("cache")), ..Default::default() };
    let (first, cached) = harvest_binary(&bin, None, &env).unwrap();
    assert!(!cached);
    assert_eq!(first.menus.len(), 1);
    assert!(first.warnings.iter().any(|w| w.contains("nests deeper than")), "{:?}", first.warnings);
    let (second, cached) = harvest_binary(&bin, None, &env).unwrap();
    assert!(cached, "loaded from the cache");
    assert_eq!(second.menus, first.menus);
}

/// H1-12: temp names were `.<file>.<pid>.tmp`, shared by two stores in
/// one process; a counter makes each unique.
#[test]
fn concurrent_stores_in_one_process_use_their_own_temp_files() {
    let p = Path::new("/c/harvest/app-1.json");
    let (a, b) = (cache::temp_path(p), cache::temp_path(p));
    assert_ne!(a, b);
    let pid = std::process::id().to_string();
    for t in [&a, &b] {
        assert_eq!(t.parent(), p.parent());
        let name = t.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with(".app-1.json.") && name.ends_with(".tmp") && name.contains(&pid), "{name}");
    }
    let f = Fixture::new();
    let (draft, _) = harvest_binary(&f.bin(), Some("com.example.App"), &HarvestEnv { cache_dir: None, ..f.env.clone() }).unwrap();
    let dir = f.env.cache_dir.clone().unwrap();
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                for _ in 0..25 {
                    cache::store(&dir, &draft, Some("com.example.App")).unwrap();
                }
            });
        }
    });
    let id = identify(&f.bin()).unwrap();
    assert_eq!(cache::load(&dir, &id, Some("com.example.App")).as_ref(), Some(&draft));
    let left: Vec<_> = std::fs::read_dir(dir.join("harvest")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, [f.cache_file().file_name().unwrap().to_owned()], "no temp files left");
}
