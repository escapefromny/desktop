//! The toolkit a harvested binary links (R4-3): GTK 3, GTK 4, both or
//! neither, from its own `DT_NEEDED` list, kept through the cache.

use super::support::{write_exe, ElfBuilder};
use crate::harvest::cache::{cache_path, CACHE_VERSION};
use crate::harvest::scan::ScanResult;
use crate::harvest::{
    build_draft, harvest_binary, AppDraft, BinaryIdentity, HarvestEnv, ToolkitDraft,
};

fn identity() -> BinaryIdentity {
    BinaryIdentity {
        path: "/usr/bin/example".into(),
        mtime_secs: 0,
        mtime_nanos: 0,
        size: 1,
        build_id: None,
    }
}

fn toolkit(needed: &[&str]) -> ToolkitDraft {
    let mut scan = ScanResult::default();
    scan.needed = needed.iter().map(|s| s.to_string()).collect();
    build_draft(identity(), scan).toolkit
}

#[test]
fn the_binary_s_own_gtk_is_read_from_its_needed_list() {
    // (needed, gtk3, gtk4)
    let cases: &[(&[&str], bool, bool)] = &[
        (&[], false, false),
        (&["libc.so.6"], false, false),
        (&["libgtk-4.so.1", "libadwaita-1.so.0"], false, true),
        (&["libgtk-3.so.0", "libgdk-3.so.0"], true, false),
        (&["libgtk-3.so.0", "libgtk-4.so.1"], true, true),
        // Not GTK itself: GTK 4 widget libraries, a portal's GTK 4 glue,
        // GDK alone.
        (
            &[
                "libgtksourceview-5.so.0",
                "libportal-gtk4.so.1",
                "libglycin-gtk4-2.so.0",
            ],
            false,
            false,
        ),
        (&["libgdk-3.so.0"], false, false),
        // A future soname is still that GTK.
        (&["libgtk-4.so.2"], false, true),
    ];
    for (needed, gtk3, gtk4) in cases {
        let t = toolkit(needed);
        assert_eq!((t.gtk3, t.gtk4), (*gtk3, *gtk4), "{needed:?}");
    }
}

#[test]
fn only_a_binary_that_links_gtk_4_and_not_gtk_3_is_gtk_4_only() {
    let t = |gtk3, gtk4| ToolkitDraft {
        gtk3,
        gtk4,
        ..ToolkitDraft::default()
    };
    assert!(t(false, true).gtk4_only());
    assert!(!t(true, true).gtk4_only(), "both");
    assert!(!t(true, false).gtk4_only(), "GTK 3");
    assert!(!t(false, false).gtk4_only(), "neither (or not known)");
    assert!(toolkit(&["libgtk-4.so.1", "libadwaita-1.so.0"]).gtk4_only());
}

#[test]
fn a_draft_saved_without_the_toolkit_s_gtk_reads_as_neither() {
    let draft = build_draft(identity(), ScanResult::default());
    let mut json: serde_json::Value = serde_json::to_value(&draft).unwrap();
    // Only what is linked is written.
    assert!(
        json["toolkit"].get("gtk3").is_none() && json["toolkit"].get("gtk4").is_none(),
        "{json}"
    );
    json["toolkit"] = serde_json::json!({"libadwaita": true});
    let read: AppDraft = serde_json::from_value(json).unwrap();
    assert!(!read.toolkit.gtk3 && !read.toolkit.gtk4 && !read.toolkit.gtk4_only());
    let mut gtk4 = draft.clone();
    gtk4.toolkit.gtk4 = true;
    let back: AppDraft = serde_json::from_str(&serde_json::to_string(&gtk4).unwrap()).unwrap();
    assert_eq!(back, gtk4);
}

/// A binary linking `needed`, harvested through a cache in `dir`.
fn harvest(dir: &std::path::Path, needed: &[&str]) -> (std::path::PathBuf, HarvestEnv) {
    let mut elf = ElfBuilder::new()
        .section(".text", &[0; 4])
        .build_id(&[1, 2, 3, 4]);
    for n in needed {
        elf = elf.needed(n);
    }
    let bin = dir.join("bin/app");
    write_exe(&bin, &elf.build());
    let env = HarvestEnv {
        cache_dir: Some(dir.join("cache")),
        ..HarvestEnv::default()
    };
    (bin.canonicalize().unwrap(), env)
}

#[test]
fn the_gtk_linked_survives_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let (bin, env) = harvest(dir.path(), &["libgtk-4.so.1"]);
    let (fresh, cached) = harvest_binary(&bin, Some("org.example.App"), &env).unwrap();
    assert!(!cached && fresh.toolkit.gtk4_only(), "{:?}", fresh.toolkit);
    let (again, cached) = harvest_binary(&bin, Some("org.example.App"), &env).unwrap();
    assert!(cached && again.toolkit.gtk4_only(), "{:?}", again.toolkit);
}

#[test]
fn a_cache_file_from_before_the_gtk_was_recorded_is_harvested_again() {
    // 5 since the primary-menu mark (gtk4-inject-r2 F2), which keeps 4's
    // gtk fields.
    assert_eq!(CACHE_VERSION, 5);
    let dir = tempfile::tempdir().unwrap();
    let (bin, env) = harvest(dir.path(), &["libgtk-4.so.1"]);
    harvest_binary(&bin, Some("org.example.App"), &env).unwrap();
    let file = cache_path(
        env.cache_dir.as_ref().unwrap(),
        &bin,
        Some("org.example.App"),
    );
    // As version 3 wrote it: the same draft, no gtk fields.
    let text = std::fs::read_to_string(&file).unwrap();
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    old["version"] = 3.into();
    old["draft"]["toolkit"] = serde_json::json!({});
    std::fs::write(&file, old.to_string()).unwrap();
    let (draft, cached) = harvest_binary(&bin, Some("org.example.App"), &env).unwrap();
    assert!(!cached, "a version 3 entry was used");
    assert!(draft.toolkit.gtk4_only());
}
