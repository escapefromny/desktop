//! Read-only checks against the apps installed on this machine (P0.4).
//! They depend on the machine, so they are opt-in:
//! `SNAKE_HOST_APPS_TESTS=1 cargo test -- --ignored host_`. They read files
//! only (desktop files, binaries, libraries, bundles) and never launch an app.

use crate::harvest::gvdb::Gvdb;
use crate::harvest::{gresource, harvest_app, AppDraft, HarvestEnv, MenuEntry, ResourceOrigin};

fn enabled() -> bool {
    std::env::var("SNAKE_HOST_APPS_TESTS").as_deref() == Ok("1")
}

/// The machine's directories, with no cache so every run harvests.
fn env() -> HarvestEnv {
    HarvestEnv { cache_dir: None, ..HarvestEnv::from_env() }
}

fn draft(app: &str) -> AppDraft {
    let h = harvest_app(app, &env()).unwrap_or_else(|e| panic!("{app}: {e}"));
    h.draft
}

fn menu_ids(d: &AppDraft) -> Vec<&str> {
    d.menus.iter().map(|m| m.id.as_str()).collect()
}

fn actions(d: &AppDraft, menu: &str) -> Vec<String> {
    fn walk(es: &[MenuEntry], out: &mut Vec<String>) {
        for e in es {
            match e {
                MenuEntry::Item(i) => out.extend(i.action.clone()),
                MenuEntry::Section(g) | MenuEntry::Submenu(g) => walk(&g.entries, out),
            }
        }
    }
    let mut out = Vec::new();
    for m in d.menus.iter().filter(|m| m.id == menu) {
        walk(&m.entries, &mut out);
    }
    out
}

fn counts(d: &AppDraft) -> (usize, usize, usize) {
    let acc = d.shortcuts.iter().filter(|s| s.accelerator.is_some()).count();
    let act = d.shortcuts.iter().filter(|s| s.action_name.is_some()).count();
    (d.shortcuts.len(), acc, act)
}

#[test]
#[ignore = "reads this machine's installed apps; set SNAKE_HOST_APPS_TESTS=1"]
fn host_text_editor_from_its_elf_section() {
    if !enabled() {
        return;
    }
    let d = draft("org.gnome.TextEditor");
    assert!(d.menus.iter().all(|m| matches!(&m.provenance.origin, ResourceOrigin::ElfSection { section, .. } if section == ".gresource.editor")));
    let ids = menu_ids(&d);
    assert!(ids.contains(&"primary_menu_model") && ids.contains(&"tab_menu"), "{ids:?}");
    let a = actions(&d, "primary_menu_model");
    for want in ["app.new-window", "page.save", "page.save-as", "page.print", "app.about"] {
        assert!(a.iter().any(|x| x == want), "{want} not in {a:?}");
    }
    assert_eq!(counts(&d), (51, 51, 0));
    assert!(d.warnings.is_empty(), "{:?}", d.warnings);
}

#[test]
#[ignore = "reads this machine's installed apps; set SNAKE_HOST_APPS_TESTS=1"]
fn host_loupe_from_inline_templates_and_embedded_blob() {
    if !enabled() {
        return;
    }
    let d = draft("org.gnome.Loupe");
    let ids = menu_ids(&d);
    for want in ["primary_menu", "image_menu", "aspect_ratio_menu"] {
        assert!(ids.contains(&want), "{ids:?}");
    }
    assert!(d.menus.iter().all(|m| matches!(m.provenance.origin, ResourceOrigin::Inline { .. })));
    let a = actions(&d, "primary_menu");
    for want in ["app.new-window", "win.open", "win.print", "win.set-background", "win.trash", "app.help", "app.shortcuts", "win.about"] {
        assert!(a.iter().any(|x| x == want), "{want} not in {a:?}");
    }
    // shortcuts-dialog.ui lives in the embedded (unaligned) blob.
    assert!(d.shortcuts.iter().all(|s| matches!(s.provenance.origin, ResourceOrigin::EmbeddedBlob { .. })));
    assert_eq!(counts(&d), (40, 35, 5));
    assert!(d.warnings.is_empty(), "{:?}", d.warnings);
}

#[test]
#[ignore = "reads this machine's installed apps; set SNAKE_HOST_APPS_TESTS=1"]
fn host_papers_from_its_blob_and_private_libraries() {
    if !enabled() {
        return;
    }
    let d = draft("org.gnome.Papers");
    let ids = menu_ids(&d);
    for want in ["document_menu", "app_menu", "sidebar_menu", "view-popup-menu", "search_options", "links-menu"] {
        assert!(ids.contains(&want), "{ids:?}");
    }
    let a = actions(&d, "document_menu");
    for want in ["doc.print", "win.fullscreen", "win.presentation", "doc.open-copy", "doc.save-as", "doc.show-properties"] {
        assert!(a.iter().any(|x| x == want), "{want} not in {a:?}");
    }
    assert_eq!(counts(&d), (56, 47, 10));
    let deps: Vec<String> = d.dependencies.iter().map(|x| x.path.display().to_string()).collect();
    assert!(deps.iter().any(|p| p.contains("libppsview")), "{deps:?}");
    assert!(d.sources.iter().any(|s| s.file.to_string_lossy().contains("libppsview")), "libppsview's section was read");
    assert!(!deps.iter().any(|p| p.contains("libgtk") || p.contains("libadwaita")));
    assert!(d.warnings.is_empty(), "{:?}", d.warnings);
}

#[test]
#[ignore = "reads this machine's installed apps; set SNAKE_HOST_APPS_TESTS=1"]
fn host_resources_from_an_external_bundle() {
    if !enabled() {
        return;
    }
    let d = draft("net.nokyan.Resources");
    assert!(menu_ids(&d).contains(&"primary_menu"));
    assert!(d.menus.iter().all(|m| matches!(m.provenance.origin, ResourceOrigin::ExternalFile { .. })));
    assert!(d.menus.iter().all(|m| m.provenance.file.ends_with("resources.gresource")));
    // Context menus are kept as the app defines them, with their own ids.
    assert!(actions(&d, "primary_menu").iter().all(|a| !a.contains("kill")));
    assert_eq!(counts(&d), (10, 0, 10));
}

#[test]
#[ignore = "reads this machine's installed apps; set SNAKE_HOST_APPS_TESTS=1"]
fn host_nautilus_from_its_elf_section() {
    if !enabled() {
        return;
    }
    let d = draft("org.gnome.Nautilus");
    let ids = menu_ids(&d);
    for want in ["app_menu", "background-menu", "selection-menu"] {
        assert!(ids.contains(&want), "{ids:?}");
    }
    assert!(d.shortcuts.len() > 40);
    assert!(d.warnings.is_empty(), "{:?}", d.warnings);
}

#[test]
#[ignore = "reads this machine's installed apps; set SNAKE_HOST_APPS_TESTS=1"]
fn host_gvdb_lookup_matches_the_listing() {
    if !enabled() {
        return;
    }
    // Native hash lookup of every entry of a real, compressed bundle.
    let data = std::fs::read("/usr/share/resources/resources.gresource").unwrap();
    let db = Gvdb::open(&data).unwrap();
    assert_eq!(db.len(), data.len());
    let entries = db.entries();
    assert!(entries.len() >= 60);
    for (name, value) in entries {
        assert_eq!(db.lookup(&name), Some(value), "{name}");
        gresource::decode_value(value).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
}

/// H1-8: Settings needs 48 libraries, many outside the toolkit list
/// (libwacom, libcups, samba...). Only those with a `.gresource` section
/// are followed; its menus come from the binary itself.
#[test]
#[ignore = "reads this machine's installed apps; set SNAKE_HOST_APPS_TESTS=1"]
fn host_settings_follows_only_libraries_with_resources() {
    if !enabled() {
        return;
    }
    let d = draft("org.gnome.Settings");
    assert!(d.menus.len() >= 4, "{:?}", menu_ids(&d));
    assert!(d.menus.iter().all(|m| m.provenance.file == d.identity.path));
    // Every panel's section (26 on this machine) is read as a section,
    // not left to the embedded-blob fallback by the per-file cap.
    let from = |kind: fn(&ResourceOrigin) -> bool| d.sources.iter().filter(|s| kind(&s.origin)).count();
    assert!(from(|o| matches!(o, ResourceOrigin::ElfSection { .. })) > 100);
    assert_eq!(from(|o| matches!(o, ResourceOrigin::EmbeddedBlob { .. })), 0);
    assert!(d.warnings.is_empty(), "{:?}", d.warnings);
    for dep in d.dependencies.iter().filter(|p| p.path.extension().is_none_or(|x| x != "gresource")) {
        let src = crate::harvest::elf::FileSource::open(&dep.path).unwrap();
        let secs = crate::harvest::elf::sections(&src).unwrap();
        assert!(secs.iter().any(|s| s.name.starts_with(".gresource")), "{}", dep.path.display());
    }
}
