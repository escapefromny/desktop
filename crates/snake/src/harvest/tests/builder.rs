use super::support::fixture;
use crate::harvest::builder::{menus, menus_checked, parse_bool, MAX_MENU_DEPTH};
use crate::harvest::model::*;
use crate::harvest::shortcuts::shortcuts;
use crate::harvest::xml::parse;
use std::path::PathBuf;

fn prov() -> Provenance {
    Provenance { file: PathBuf::from("/bin/x"), origin: ResourceOrigin::Inline { offset: 0 } }
}

fn item(e: &MenuEntry) -> &MenuItemDraft {
    match e {
        MenuEntry::Item(i) => i,
        other => panic!("not an item: {other:?}"),
    }
}

fn group(e: &MenuEntry) -> &MenuGroup {
    match e {
        MenuEntry::Section(g) | MenuEntry::Submenu(g) => g,
        other => panic!("not a group: {other:?}"),
    }
}

fn label(text: &str, translatable: bool, context: Option<&str>) -> Option<Label> {
    Some(Label { text: text.into(), translatable, context: context.map(String::from) })
}

#[test]
fn every_menu_with_its_structure() {
    let root = parse(&fixture("menus.ui")).unwrap();
    let ms = menus(&root, &prov());
    let ids: Vec<&str> = ms.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["primary_menu", "context_menu"]);
    let p = &ms[0];
    assert_eq!(p.provenance, prov());
    assert_eq!(p.entries.len(), 5);
    assert!(p.entries.iter().all(|e| matches!(e, MenuEntry::Section(_))));

    let zoom = item(&group(&p.entries[0]).entries[0]);
    assert_eq!(zoom.custom.as_deref(), Some("zoom"));
    assert_eq!(zoom.label, None);
    assert_eq!(zoom.action, None);

    let files = &group(&p.entries[1]).entries;
    let new_window = item(&files[0]);
    assert_eq!(new_window.label, label("_New Window", true, None));
    assert_eq!(new_window.action.as_deref(), Some("app.new-window"));
    assert_eq!(new_window.accel.as_deref(), Some("<Primary>n"));
    assert_eq!(new_window.accel_from, Some(AccelFrom::MenuAttribute));
    let open = item(&files[1]);
    assert_eq!(open.label, label("_Open…", true, Some("menu")), "attributes in any order");
    assert_eq!(open.accel, None);
    let save_as = item(&files[2]);
    assert_eq!(save_as.attributes, vec![("id".to_string(), "save-as".to_string())]);
    assert_eq!(save_as.label, label("Save _As...", true, None));

    let rotate = group(&p.entries[2]);
    assert!(matches!(p.entries[2], MenuEntry::Section(_)));
    assert_eq!(rotate.label, label("Rotate", true, None));
    assert_eq!(rotate.display_hint.as_deref(), Some("inline-buttons"));
    assert_eq!(item(&rotate.entries[0]).custom.as_deref(), Some("rotate-left"));

    let view = &group(&p.entries[3]).entries;
    let fullscreen = item(&view[0]);
    assert_eq!(fullscreen.hidden_when.as_deref(), Some("action-disabled"));
    assert_eq!(fullscreen.label, label("Fullscreen", false, None));
    assert!(matches!(view[1], MenuEntry::Submenu(_)));
    let sort = group(&view[1]);
    assert_eq!(sort.label, label("_Sort By", true, None));
    let by = &group(&sort.entries[0]).entries;
    assert_eq!(item(&by[0]).target, Some(Target { value: "name".into(), variant_type: None }));
    assert_eq!(item(&by[1]).target, Some(Target { value: "'size'".into(), variant_type: Some("s".into()) }));
    let reverse = item(&sort.entries[1]);
    assert_eq!(reverse.label, label("Reverse <Order> & More", false, None), "CDATA label");
    assert_eq!(reverse.target, Some(Target { value: "true".into(), variant_type: Some("b".into()) }));
    // <item> with <link name="submenu"> is a submenu.
    assert!(matches!(view[2], MenuEntry::Submenu(_)));
    let export = group(&view[2]);
    assert_eq!(export.label, label("_Export", true, None));
    assert_eq!(item(&export.entries[0]).action.as_deref(), Some("win.export-pdf"));

    let c = &ms[1];
    assert_eq!(c.entries.len(), 2, "items directly in a menu");
    assert_eq!(item(&c.entries[0]).action.as_deref(), Some("win.copy"));
}

#[test]
fn link_section_and_odd_menus() {
    let doc = r#"<interface><menu>
        <item><attribute name="label">Group</attribute><attribute name="action">x.y</attribute>
          <link name="section"><item><attribute name="label">Inner</attribute></item></link></item>
        <item><link name="other"/><attribute name="icon">i</attribute></item>
        <unknown/><attribute name="label">menu-level</attribute>
        <section><attribute name="foo">bar</attribute></section>
      </menu>
      <object class="X"><child><menu id="nested"/></child></object></interface>"#;
    let ms = menus(&parse(doc).unwrap(), &prov());
    assert_eq!(ms.len(), 2);
    assert_eq!(ms[0].id, "", "a menu without an id keeps an empty id");
    assert_eq!(ms[1].id, "nested");
    assert_eq!(ms[0].entries.len(), 3);
    assert!(matches!(ms[0].entries[0], MenuEntry::Section(_)));
    let g = group(&ms[0].entries[0]);
    assert_eq!(g.label, label("Group", false, None));
    assert_eq!(g.attributes, vec![("action".to_string(), "x.y".to_string())]);
    assert_eq!(g.entries.len(), 1);
    let plain = item(&ms[0].entries[1]);
    assert_eq!(plain.attributes, vec![("icon".to_string(), "i".to_string())], "unknown link names are ignored");
    assert_eq!(group(&ms[0].entries[2]).attributes, vec![("foo".to_string(), "bar".to_string())]);
    assert!(menus(&parse("<menu id=\"root\"/>").unwrap(), &prov())[0].entries.is_empty());
}

#[test]
fn gtkbuilder_booleans() {
    for t in ["yes", "YES", "true", "True", "1", "y", "t", " yes "] {
        assert!(parse_bool(t), "{t}");
    }
    for f in ["no", "false", "0", "", "maybe"] {
        assert!(!parse_bool(f), "{f}");
    }
}

#[test]
fn adw_shortcuts_dialog() {
    let s = shortcuts(&parse(&fixture("shortcuts-adw.ui")).unwrap(), &prov());
    assert_eq!(s.len(), 10);
    assert_eq!(s[0].title, Label { text: "Open".into(), translatable: true, context: Some("shortcut window".into()) });
    assert_eq!(s[0].group.as_deref(), Some("General"));
    assert_eq!(s[0].accelerator.as_deref(), Some("<ctrl>o"));
    assert_eq!(s[0].action_name, None);
    assert_eq!(s[2].action_name.as_deref(), Some("app.shortcuts"));
    assert_eq!(s[2].accelerator, None);
    assert_eq!(s[4].group.as_deref(), Some("View"));
    assert_eq!(s[4].accelerator.as_deref(), Some("F11 <ctrl><shift>f"));
    assert_eq!(s[9].action_name.as_deref(), Some("win.present"));
}

#[test]
fn gtk_shortcuts_window() {
    let s = shortcuts(&parse(&fixture("shortcuts-gtk.ui")).unwrap(), &prov());
    let titles: Vec<&str> = s.iter().map(|x| x.title.text.as_str()).collect();
    assert_eq!(titles, ["Open a document", "Print", "Both", "Untitled group item"], "an empty item is dropped");
    assert_eq!(s[0].group.as_deref(), Some("Documents"), "the group title wins over the section title");
    assert_eq!(s[0].accelerator.as_deref(), Some("<Primary>o"));
    assert_eq!(s[1].action_name.as_deref(), Some("win.print"));
    assert_eq!((s[2].accelerator.as_deref(), s[2].action_name.as_deref()), (Some("<Primary>b"), Some("win.both")));
    assert_eq!(s[3].group.as_deref(), Some("Example"), "a group without a title inherits the section's");
}

#[test]
fn documents_without_menus_or_shortcuts() {
    let root = parse(&fixture("shortcuts-gtk.ui")).unwrap();
    assert!(menus(&root, &prov()).is_empty());
    let root = parse(&fixture("menus.ui")).unwrap();
    assert!(shortcuts(&root, &prov()).is_empty());
    let odd = r#"<interface><object class="AdwShortcutsItem"><property name="accelerator"> </property></object>
        <object class="AdwShortcutsItem"><property name="action-name">a.b</property></object></interface>"#;
    let s = shortcuts(&parse(odd).unwrap(), &prov());
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].title.text, "");
    assert_eq!(s[0].group, None);
}

/// `n` nested sections around one item.
fn nested(n: usize) -> String {
    format!(
        "<interface><menu id=\"deep\">{}<item><attribute name=\"label\">x</attribute></item>{}</menu></interface>",
        "<section>".repeat(n),
        "</section>".repeat(n)
    )
}

/// Sections down to the first item (or empty section) at the bottom.
fn depth(es: &[MenuEntry]) -> usize {
    match es.first() {
        Some(MenuEntry::Section(g)) | Some(MenuEntry::Submenu(g)) => 1 + depth(&g.entries),
        _ => 0,
    }
}

/// H1-11: menus nested deeper than MAX_MENU_DEPTH are cut with a warning
/// (the cache could not read them back: serde_json stops at 128 levels).
#[test]
fn menu_nesting_is_capped_with_a_warning() {
    let mut warnings = Vec::new();
    let fits = menus_checked(&parse(&nested(MAX_MENU_DEPTH - 1)).unwrap(), &prov(), &mut warnings);
    assert_eq!(depth(&fits[0].entries), MAX_MENU_DEPTH - 1);
    assert!(item(innermost(&fits[0].entries)).label.is_some(), "the item is kept");
    assert!(warnings.is_empty(), "{warnings:?}");
    for n in [MAX_MENU_DEPTH, 100] {
        let cut = menus_checked(&parse(&nested(n)).unwrap(), &prov(), &mut warnings);
        assert_eq!(depth(&cut[0].entries), MAX_MENU_DEPTH, "{n}");
        assert!(is_empty_group(innermost(&cut[0].entries)), "{n}");
    }
    assert_eq!(warnings.len(), 2);
    assert!(warnings[0].contains("menu \"deep\" nests deeper than 16 levels"), "{}", warnings[0]);
    // A link item nests like a section.
    let link = format!(
        "<interface><menu id=\"l\"><item><link name=\"submenu\">{}</link></item></menu></interface>",
        nested(MAX_MENU_DEPTH).trim_start_matches("<interface><menu id=\"deep\">").trim_end_matches("</menu></interface>")
    );
    let mut warnings = Vec::new();
    let cut = menus_checked(&parse(&link).unwrap(), &prov(), &mut warnings);
    assert_eq!(depth(&cut[0].entries), MAX_MENU_DEPTH);
    assert_eq!(warnings.len(), 1);
    assert_eq!(menus(&parse(&nested(100)).unwrap(), &prov()).len(), 1, "menus() drops the warnings");
}

fn innermost(es: &[MenuEntry]) -> &MenuEntry {
    match &es[0] {
        MenuEntry::Section(g) | MenuEntry::Submenu(g) if !g.entries.is_empty() => innermost(&g.entries),
        e => e,
    }
}

fn is_empty_group(e: &MenuEntry) -> bool {
    matches!(e, MenuEntry::Section(g) | MenuEntry::Submenu(g) if g.entries.is_empty())
}
