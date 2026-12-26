//! `snake dump --placements` after gtk4-inject-r4 H: a primary menu is
//! marked as one, and the items dedupe or rule 1 took out of an untitled
//! menu get a line each, before its sections and their votes.

use super::primary_fixtures::{primary_ui, CALCULATOR, YELP};
use super::*;
use crate::frame::build_traced;
use crate::frame::untitled::Reason;
use crate::resolve::harvested::Harvested;
use crate::resolve::placements::{placements, render_app, AppReport, Found, Outcome};

fn report(id: &str, name: &str, ui: &str) -> String {
    let h = Harvested::from_draft(&draft(ui));
    render_app(&AppReport {
        id: id.into(),
        name: name.into(),
        binary: "/usr/bin/x".into(),
        found: Found::Installed,
        outcome: Outcome::Frame { placements: placements(name, &h), curated: false },
    })
}

#[test]
fn yelp_golden() {
    assert_eq!(report("org.gnome.Yelp", "Help", &primary_ui(YELP, "")), "\
org.gnome.Yelp \"Help\" [installed] /usr/bin/x
  untitled menu 0 (the app's primary menu): harvest /usr/bin/example [inline@0x0]
    About Help -> AppName (the frame's place for about)
    [New Window, Find in Page…, Print…] -> File (majority); votes: New Window=File/verb, Find in Page…=Edit/verb, Print…=File/verb
    [Previous Page, Next Page] -> View (no votes, so View); votes: none
    [All Help] -> View (no votes, so View); votes: none
");
}

#[test]
fn calculator_golden() {
    assert_eq!(report("org.gnome.Calculator", "Calculator", &primary_ui(CALCULATOR, "")), "\
org.gnome.Calculator \"Calculator\" [installed] /usr/bin/x
  untitled menu 0 (the app's primary menu): harvest /usr/bin/example [inline@0x0]
    [Clear History] -> Edit (majority); votes: Clear History=Edit/verb
    [Automatic, Fixed, Scientific, Engineering] -> View (majority); votes: Automatic=View/state, Fixed=View/state, Scientific=View/state, Engineering=View/state
");
}

/// A window whose header bar's menu button (`primary` or not) shows a
/// menu with a nested Settings and a nested second About.
fn nested_ui(primary: bool) -> String {
    let body = r#"<menu id="primary_menu">
      <section><item><attribute name="label">About Foo</attribute><attribute name="action">app.about</attribute></item>
        <item><attribute name="label">Frob</attribute><attribute name="action">win.frob</attribute></item></section>
      <section><submenu><attribute name="label">More</attribute>
        <item><attribute name="label">Settings</attribute><attribute name="action">app.settings</attribute></item>
        <item><attribute name="label">About Again</attribute><attribute name="action">app.show-about</attribute></item>
      </submenu></section>
    </menu>"#;
    ui(&format!("{body}<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"AdwHeaderBar\"><child type=\"end\"><object class=\"GtkMenuButton\"><property name=\"menu-model\">primary_menu</property><property name=\"primary\">{primary}</property></object></child></object></child></template>"))
}

fn reasons(ui: &str) -> Vec<(String, Reason)> {
    let h = Harvested::from_draft(&draft(ui));
    placements("Foo", &h).iter().map(|p| (p.items[0].clone(), p.reason)).collect()
}

#[test]
fn rule_1_moves_and_drops_get_a_line_each() {
    // Not the primary menu: no item has a role, so `split` leaves it
    // untitled, and rule 1 takes the nested Preferences (moved) and the
    // nested About the frame shows already (dedupe took the first About,
    // a direct child).
    let ui = nested_ui(false);
    assert_eq!(
        reasons(&ui),
        [
            ("About Foo".to_string(), Reason::Slot("about")),
            ("Settings".to_string(), Reason::AppCommand("preferences")),
            ("About Again".to_string(), Reason::Shown("about")),
            ("Frob".to_string(), Reason::NoSignal),
        ]
    );
    let text = report("x", "Foo", &ui);
    assert!(text.contains("  untitled menu 0: harvest"), "{text}");
    assert!(text.contains("    Settings -> AppName (rule 1, the app's preferences)\n"), "{text}");
    assert!(text.contains("    About Again -> AppName (rule 1, the app's about, shown already: left out)\n"), "{text}");
}

#[test]
fn a_primary_menus_nested_commands_come_up_to_dedupe() {
    // The primary menu: `split` lifts its nested app-level commands to
    // its own items first (R4-3), so dedupe moves Settings, a direct
    // child now; About Again (another action) is no duplicate for dedupe,
    // and rule 1 leaves it out. Where each goes is the same as above.
    let ui = nested_ui(true);
    assert_eq!(
        reasons(&ui),
        [
            ("About Foo".to_string(), Reason::Slot("about")),
            ("Settings".to_string(), Reason::Slot("preferences")),
            ("About Again".to_string(), Reason::Shown("about")),
            ("Frob".to_string(), Reason::NoSignal),
        ]
    );
    let text = report("x", "Foo", &ui);
    assert!(text.contains("  untitled menu 0 (the app's primary menu): harvest"), "{text}");
    assert!(text.contains("    Settings -> AppName (the frame's place for preferences)\n"), "{text}");
}

#[test]
fn the_modules_primary_menu_is_reported_as_one() {
    // Its leftovers, split as the harvest's, are the app's primary menu;
    // a menu the module marks `untitled` is not.
    use super::primary_fixtures::exported;
    use super::primary_submenus::{leaf, module};
    let trace = |menus| build_traced(&FrameInput { app_name: "Help".into(), menus, ..FrameInput::default() }).1;
    let primary = trace(exported(YELP, "Help", true));
    assert_eq!(primary.len(), 4, "{primary:?}");
    assert!(primary.iter().all(|p| p.primary && p.provenance == "gtk4-menus 0.1.0"), "{primary:?}");
    let untitled = trace(module("", "untitled", vec![leaf("Frob", "win.frob")]));
    assert_eq!(untitled.len(), 1, "{untitled:?}");
    assert!(!untitled[0].primary);
}
