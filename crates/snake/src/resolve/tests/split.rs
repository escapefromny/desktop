//! B1-6: which harvested menus step 4 takes (the app's own, shown from a
//! bar) and where their items go (`split`): the rules, and the helpers the
//! per-app shapes (`split_apps`) share.

use super::*;
use crate::menu::MenuRole;
use crate::resolve::harvested::Harvested;

/// A header bar with a menu button for each menu id.
pub(super) fn header(ids: &[&str]) -> String {
    let buttons: String = ids
        .iter()
        .map(|id| format!("<child type=\"end\"><object class=\"GtkMenuButton\"><property name=\"menu-model\">{id}</property></object></child>"))
        .collect();
    format!("<template class=\"AppWindow\" parent=\"AdwApplicationWindow\"><child><object class=\"AdwHeaderBar\">{buttons}</object></child></template>")
}

/// A `<menu>` of sections, each of (label, action) items.
pub(super) fn sections(id: &str, sections: &[&[(&str, &str)]]) -> String {
    let body: String = sections
        .iter()
        .map(|items| {
            let items: String = items
                .iter()
                .map(|(l, a)| format!("<item><attribute name=\"label\">{l}</attribute><attribute name=\"action\">{a}</attribute></item>"))
                .collect();
            format!("<section>{items}</section>")
        })
        .collect();
    format!("<menu id=\"{id}\">{body}</menu>")
}

/// Each source menu: (label, role, its items' labels).
pub(super) fn shape(h: &Harvested) -> Vec<(String, Option<MenuRole>, Vec<String>)> {
    h.menus
        .iter()
        .map(|m| (m.label.clone(), m.role, labels(&m.children)))
        .collect()
}

pub(super) fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn a_menu_bar_model_gives_one_menu_per_submenu() {
    let body = r#"<menu id="bar_model">
      <submenu><attribute name="label">_Fichier</attribute>
        <item><attribute name="label">_Ouvrir</attribute><attribute name="action">win.open</attribute></item>
      </submenu>
      <submenu><attribute name="label">_Outils</attribute>
        <item><attribute name="label">_Compter</attribute><attribute name="action">win.count</attribute></item>
      </submenu>
    </menu>
    <object class="GtkPopoverMenuBar"><property name="menu-model">bar_model</property></object>"#;
    let h = Harvested::from_draft(&draft(&ui(body)));
    // Untagged, with their own labels: the frame detects each one's role
    // (by actions, then label) as for an exported menu bar.
    assert_eq!(
        shape(&h),
        [
            ("Fichier".into(), None, s(&["Ouvrir"])),
            ("Outils".into(), None, s(&["Compter"]))
        ]
    );
    let f = framed(h.menus.clone(), vec![]);
    assert!(f
        .menus
        .iter()
        .any(|m| m.key == "file" && labels(&m.items).contains(&"Ouvrir".to_string())));
    assert!(f.menus.iter().any(|m| m.label == "Outils"));
}

#[test]
fn a_submenu_in_a_primary_menu_takes_its_items_role() {
    let body = format!(
        r#"<menu id="primary_menu"><section>
          <item><attribute name="label">_Save</attribute><attribute name="action">win.save</attribute></item>
          <submenu><attribute name="label">_Zoom</attribute>
            <item><attribute name="label">_In</attribute><attribute name="action">win.zoom-in</attribute></item>
            <item><attribute name="label">_Out</attribute><attribute name="action">win.zoom-out</attribute></item>
          </submenu>
        </section></menu>{}"#,
        header(&["primary_menu"])
    );
    let h = Harvested::from_draft(&draft(&ui(&body)));
    assert_eq!(
        shape(&h),
        [
            ("File".into(), Some(MenuRole::File), s(&["Save"])),
            ("View".into(), Some(MenuRole::View), s(&["Zoom"]))
        ]
    );
}

#[test]
fn a_section_tie_goes_to_its_first_role_and_mixed_menus_give_no_menu_role() {
    // Section: Print (File) and Find (Edit) tie; Wobble has none of its
    // own, so the first of the tied roles (File) places it. The menu has
    // two roles, so the section of Spin alone gets none: an untitled menu,
    // which the frame places by vote (F2).
    let body = format!(
        "{}{}",
        sections(
            "primary_menu",
            &[
                &[
                    ("Print", "win.print"),
                    ("Find", "win.find"),
                    ("Wobble", "win.wobble")
                ],
                &[("Spin", "win.spin")]
            ]
        ),
        header(&["primary_menu"])
    );
    let h = Harvested::from_draft(&draft(&ui(&body)));
    assert_eq!(
        shape(&h),
        [
            ("File".into(), Some(MenuRole::File), s(&["Print", "Wobble"])),
            ("Edit".into(), Some(MenuRole::Edit), s(&["Find"])),
            (
                "".into(),
                Some(MenuRole::Untitled { primary: false }),
                s(&["Spin"])
            ),
        ]
    );
}

#[test]
fn the_same_action_with_another_target_is_another_command() {
    let body = format!(
        r#"<menu id="primary_menu"><section>
          <item><attribute name="label">By _Name</attribute><attribute name="action">win.sort</attribute><attribute name="target">name</attribute></item>
          <item><attribute name="label">By _Size</attribute><attribute name="action">win.sort</attribute><attribute name="target">size</attribute></item>
          <item><attribute name="label">By Name Again</attribute><attribute name="action">win.sort</attribute><attribute name="target">name</attribute></item>
        </section></menu>{}"#,
        header(&["primary_menu"])
    );
    let h = Harvested::from_draft(&draft(&ui(&body)));
    assert_eq!(
        shape(&h),
        [(
            "".into(),
            Some(MenuRole::Untitled { primary: false }),
            s(&["By Name", "By Size"])
        )]
    );
    // Both are one choice of a radio group (a target): stateful, View.
    let f = framed(h.menus.clone(), vec![]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert_eq!(labels(&f.menus[3].items)[..2], s(&["By Name", "By Size"]));
}

#[test]
fn a_main_menu_id_still_counts_when_no_ui_attaches_it() {
    // Apps that set the button's menu in code: the id names it.
    let h = Harvested::from_draft(&draft(&ui(&menu(
        "primary_menu",
        &[("_Open…", "win.open")],
    ))));
    assert_eq!(
        shape(&h),
        [("File".into(), Some(MenuRole::File), s(&["Open…"]))]
    );
    // A bar menu with any id counts; a menu nothing attaches does not.
    let body = format!(
        "{}{}{}",
        menu("view_options", &[("_Zoom In", "win.zoom-in")]),
        menu("other", &[("_Open", "win.open")]),
        header(&["view_options"])
    );
    let h = Harvested::from_draft(&draft(&ui(&body)));
    assert_eq!(
        shape(&h),
        [("View".into(), Some(MenuRole::View), s(&["Zoom In"]))]
    );
}
