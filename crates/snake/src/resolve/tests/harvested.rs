//! A harvest as step 4 takes it: the app's own menus only, sources per
//! action scope, known actions from every menu, shortcuts.

use super::*;
use crate::menu::avail::{Avail, Availability};
use crate::menu::MenuRole;
use crate::menu::wire::to_wire;
use crate::resolve::harvested::{is_main_menu, Harvested};

const PRIMARY: &str = r#"
<menu id="primary_menu">
  <section>
    <item><attribute name="label">_New Window</attribute><attribute name="action">app.new-window</attribute><attribute name="accel">&lt;Primary&gt;n</attribute></item>
    <item><attribute name="label">_Open…</attribute><attribute name="action">win.open</attribute></item>
    <item><attribute name="custom">zoom</attribute></item>
  </section>
  <section>
    <submenu>
      <attribute name="label">_Sort By</attribute>
      <item><attribute name="label">_Name</attribute><attribute name="action">win.sort</attribute><attribute name="target">name</attribute></item>
      <item><attribute name="label">_Size</attribute><attribute name="action">win.sort</attribute><attribute name="target" type="s">'size'</attribute></item>
      <item><attribute name="label">_Odd</attribute><attribute name="action">win.zoom</attribute><attribute name="target" type="i">5</attribute></item>
    </submenu>
    <item><attribute name="label">_About Example</attribute><attribute name="action">app.about</attribute></item>
  </section>
</menu>
<menu id="selection-menu">
  <item><attribute name="label">_Delete</attribute><attribute name="action">view.delete</attribute></item>
  <item><attribute name="label">_Print</attribute><attribute name="action">doc.print</attribute></item>
</menu>
<object class="AdwShortcutsItem">
  <property name="title">Print</property>
  <property name="accelerator">&lt;ctrl&gt;p</property>
</object>
<object class="AdwShortcutsItem">
  <property name="title">Find</property>
  <property name="action-name">win.find</property>
</object>
"#;

fn harvested() -> Harvested {
    Harvested::from_draft(&draft(&ui(PRIMARY)))
}

#[test]
fn only_the_main_menu_becomes_source_menus_tagged_by_role() {
    let h = harvested();
    assert_eq!(h.menus.len(), 1);
    let m = &h.menus[0];
    let from = "harvest /usr/bin/example [inline@0x0] (app /usr/bin/example, 1 bytes, mtime 0)";
    // Every item with a role is a File command, so the menu's items with
    // none (Sort By, About) follow them (`split`); the frame then moves
    // About to AppName.
    assert_eq!((m.label.as_str(), m.role, m.provenance.as_str()), ("File", Some(MenuRole::File), from));
    // Mnemonics stripped; sections become separators; widget slots and
    // items whose target cannot be passed as text are left out.
    assert_eq!(labels(&m.children), ["New Window", "Open…", "—", "Sort By", "About Example"]);
    let sort = &m.children[3];
    assert_eq!(labels(&sort.children), ["Name", "Size"]);
    // The context menu's Delete never shows.
    assert!(!format!("{:?}", h.menus).contains("view.delete"));
}

#[test]
fn sources_follow_the_action_scope() {
    let h = harvested();
    let items = &h.menus[0].children;
    // app.: exported only (AT-SPI lists no app. actions); its accel last.
    assert_eq!(items[0].sources, [gtk("app.new-window"), keys("<Primary>n")]);
    assert_eq!(items[0].accel, "<Primary>n");
    // win.: exported, then the AT-SPI window action.
    assert_eq!(items[1].sources, [gtk("win.open"), atspi("win.open")]);
    // With a target: exported only, the target as plain text.
    let sort = &items[3].children;
    assert_eq!(sort[0].sources, [Source::GtkAction { name: "win.sort".into(), target: Some("name".into()) }]);
    assert_eq!(sort[1].sources, [Source::GtkAction { name: "win.sort".into(), target: Some("size".into()) }]);
}

#[test]
fn known_actions_come_from_every_menu_but_not_app_ones() {
    let h = harvested();
    assert_eq!(h.known, ["win.open", "win.sort", "win.zoom", "view.delete", "doc.print"]);
}

#[test]
fn shortcuts_keep_title_accel_and_action() {
    let h = harvested();
    let s: Vec<_> = h.shortcuts.iter().map(|s| (s.title.as_str(), s.accel.as_deref(), s.action.as_deref())).collect();
    assert_eq!(s, [("Print", Some("<ctrl>p"), None), ("Find", None, Some("win.find"))]);
}

#[test]
fn main_menu_ids() {
    for id in ["primary_menu", "primary_menu_model", "app_menu", "App-Menu", "main_menu", "menubar", "gear_menu"] {
        assert!(is_main_menu(id), "{id}");
    }
    for id in ["context_menu", "selection-menu", "tab_menu", "view-popup-menu", "document_menu", "", "primary"] {
        assert!(!is_main_menu(id), "{id}");
    }
}

#[test]
fn a_draft_without_a_main_menu_gives_no_menus() {
    let h = Harvested::from_draft(&draft(&ui(&menu("context_menu", &[("_Copy", "win.copy")]))));
    assert!(h.menus.is_empty());
    assert_eq!(h.known, ["win.copy"]);
    // A main menu of widget slots only is no menu either.
    let slots = ui("<menu id=\"primary_menu\"><section><item><attribute name=\"custom\">z</attribute></item></section></menu>");
    assert!(Harvested::from_draft(&draft(&slots)).menus.is_empty());
}

#[test]
fn accelerators_are_written_as_the_extension_parses_them() {
    let body = r#"<menu id="primary_menu">
      <item><attribute name="label">Save _As</attribute><attribute name="action">win.save-as</attribute><attribute name="accel">&lt;ctrl&gt;&lt;shift&gt;S</attribute></item>
      <item><attribute name="label">_Odd</attribute><attribute name="action">win.odd</attribute><attribute name="accel">&lt;hyper&gt;x</attribute></item>
    </menu>"#;
    let h = Harvested::from_draft(&draft(&ui(body)));
    let items = &h.menus[0].children;
    assert_eq!(items[0].accel, "<Primary><Shift>s");
    assert_eq!(items[0].sources.last(), Some(&keys("<Primary><Shift>s")));
    // One it cannot read is dropped, with its keystroke source.
    assert_eq!(items[1].accel, "");
    assert_eq!(items[1].sources, [gtk("win.odd"), atspi("win.odd")]);
}

#[test]
fn scopes_that_are_never_exported_run_through_atspi_only() {
    let body = r#"<menu id="primary_menu">
      <item><attribute name="label">_Save</attribute><attribute name="action">page.save</attribute></item>
      <item><attribute name="label">_Mode</attribute><attribute name="action">doc.mode</attribute><attribute name="target">dual</attribute></item>
    </menu>"#;
    let h = Harvested::from_draft(&draft(&ui(body)));
    let items = &h.menus[0].children;
    assert_eq!(items[0].sources, [atspi("page.save")]);
    // A target on a scope nothing can call with one: no source at all.
    assert!(items[1].sources.is_empty());
}

/// Every item of `items`, at any depth.
fn all(items: &[Item]) -> Vec<&Item> {
    items.iter().flat_map(|i| std::iter::once(i).chain(all(&i.children))).collect()
}

#[test]
fn every_harvested_item_names_its_resource_and_binary() {
    // Review FX-5: the `.ui` resource and the app binary the harvest read,
    // by build id when it has one, on the menu, its submenus and items.
    let provenance = Provenance {
        file: "/usr/lib/example/libexample.so".into(),
        origin: ResourceOrigin::ElfSection { section: ".gresource.example".into(), resource: "/org/example/ui/window.ui".into() },
    };
    let identity = BinaryIdentity { path: "/usr/bin/example".into(), mtime_secs: 9, mtime_nanos: 0, size: 4, build_id: Some("ab12".into()) };
    let mut scan = ScanResult::default();
    scan.docs = vec![UiDoc { provenance, text: ui(PRIMARY) }];
    let h = Harvested::from_draft(&build_draft(identity, scan));
    let from = "harvest /usr/lib/example/libexample.so [.gresource.example] /org/example/ui/window.ui (app /usr/bin/example, build-id ab12)";
    let items = all(&h.menus);
    assert_eq!(items.iter().filter(|i| i.label == "Sort By" || i.label == "Name").count(), 2);
    for item in items.iter().filter(|i| !i.is_separator()) {
        assert_eq!(item.provenance, from, "{item:?}");
    }
    // Provenance is for debugging only: the extension never gets it.
    struct All;
    impl Availability for All {
        fn check(&self, _: &Item, _: &Source) -> Avail {
            Avail::Enabled
        }
    }
    let wire = serde_json::to_string(&to_wire(&h.menus[0], &All)).unwrap();
    assert!(wire.contains("win.open"), "{wire}");
    assert!(!wire.contains("ab12") && !wire.contains("window.ui"), "{wire}");
}

/// X1: a harvested item's own accelerator is shown while its action runs
/// it; the keystroke behind it is only a fallback.
#[test]
fn a_harvested_accelerator_is_shown_on_the_action_backed_item() {
    struct Exported;
    impl Availability for Exported {
        fn check(&self, _: &Item, source: &Source) -> Avail {
            match source {
                Source::GtkAction { .. } | Source::Keys { .. } => Avail::Enabled,
                _ => Avail::Missing,
            }
        }
    }
    let h = harvested();
    let item = &h.menus[0].children[0];
    let mi = to_wire(item, &Exported);
    assert_eq!((mi.id.as_str(), mi.accel.as_str()), ("x:app.new-window", "<Primary>n"));
}

#[test]
fn commands_with_no_role_are_placed_by_vote_never_in_a_menu_named_for_the_app() {
    // Two main menus whose items have no standard role: each menu's
    // leftovers are an untitled menu of their own (F2; they used to share
    // one top-level menu named for the app). With no vote they go to View,
    // each section set apart; not to AppName (neither is a primary menu).
    let docs = format!(
        "{}{}",
        menu("primary_menu", &[("Ping", "win.ping"), ("Poke", "panel.poke")]),
        menu("app_menu", &[("Spin", "win.spin")]),
    );
    let h = Harvested::from_draft(&draft(&ui(&docs)));
    let untitled = Some(MenuRole::Untitled { primary: false });
    let own: Vec<_> = h.menus.iter().map(|m| (m.label.as_str(), m.role)).collect();
    assert_eq!(own, [("", untitled), ("", untitled)]);
    assert_eq!(labels(&h.menus[0].children), ["Ping", "Poke"]);
    assert_eq!(labels(&h.menus[1].children), ["Spin"]);
    let f = frame::build(&FrameInput {
        app_name: "Example".into(),
        menus: h.menus.clone(),
        layout: vec![],
        homepage: None,
        convention: crate::frame::Convention::Gtk,
    });
    let keys: Vec<&str> = f.menus.iter().map(|m| m.key.as_str()).collect();
    assert_eq!(keys, ["app", "file", "edit", "view", "window", "help"]);
    let view = labels(&f.menus[3].items);
    assert_eq!(view, ["Ping", "Poke", "—", "Spin", "—", "Fullscreen"]);
    let app = labels(&f.menus[0].items);
    assert!(!app.iter().any(|l| l == "Ping" || l == "Spin"), "{app:?}");
}

#[test]
fn an_item_gets_the_accelerator_its_shortcut_title_gives() {
    // Papers: Print is doc.print in its menu, "Print Current Document" in
    // its shortcuts dialog. The item shows Ctrl+P and keeps it as its
    // keystroke fallback, as L1's Print did before the item replaced it.
    let docs = format!(
        "{}{}",
        r#"<menu id="app_menu"><section>
          <item><attribute name="label">_Print…</attribute><attribute name="action">doc.print</attribute></item>
          <item><attribute name="label">_Open…</attribute><attribute name="action">win.open</attribute><attribute name="accel">&lt;Primary&gt;&lt;Shift&gt;o</attribute></item>
          <item><attribute name="label">Save _All</attribute><attribute name="action">win.save</attribute><attribute name="target">all</attribute></item>
        </section></menu>"#,
        r#"<object class="AdwShortcutsItem"><property name="title">Print Current Document</property><property name="accelerator">&lt;ctrl&gt;P</property></object>
        <object class="AdwShortcutsItem"><property name="title">Open</property><property name="accelerator">&lt;ctrl&gt;o</property></object>
        <object class="AdwShortcutsItem"><property name="title">Save</property><property name="accelerator">&lt;ctrl&gt;s</property></object>"#,
    );
    let h = Harvested::from_draft(&draft(&ui(&docs)));
    let items = &h.menus[0].children;
    assert_eq!(labels(items), ["Print…", "Open…", "Save All"]);
    assert_eq!(items[0].accel, "<Primary>p");
    assert_eq!(items[0].sources, [atspi("doc.print"), keys("<Primary>p")]);
    // The app's own accelerator and the dialog's "Open" disagree: neither
    // is shown (B1-7, r7 section 6); an item with a target gets none.
    assert_eq!(items[1].accel, "");
    assert_eq!(h.key_notes, ["\"_Open…\" win.open: sources disagree (MenuAttribute <Primary><Shift>o, ShortcutTitle <Primary>o)"]);
    assert_eq!(items[2].accel, "", "{:?}", items[2].sources);
    assert!(!items[2].sources.iter().any(|s| matches!(s, Source::Keys { .. })));
}
