//! Reading the opened dialog off an accessible tree shaped like
//! libadwaita 1.9's (as read headless from real apps).

use std::collections::HashMap;

use super::super::read::*;

/// role, name, children.
#[derive(Default)]
struct Fake {
    nodes: HashMap<String, (u32, String, Vec<String>)>,
    next: usize,
}

const GENERIC: u32 = 39;
const BUTTON: u32 = 62;
const WINDOW: u32 = 23;

impl Fake {
    fn add(&mut self, role: u32, name: &str, kids: Vec<String>) -> String {
        self.next += 1;
        let id = format!("/n{}", self.next);
        self.nodes.insert(id.clone(), (role, name.into(), kids));
        id
    }

    /// An item: LIST_ITEM > GROUPING > [GENERIC > LABEL title, LABEL keys];
    /// the key label holds one GENERIC per alternative, `/` LABELs between.
    fn item(&mut self, title: &str, keys: &str, alternatives: usize) -> String {
        let t = self.add(ROLE_LABEL, title, vec![]);
        let tbox = self.add(GENERIC, "", vec![t]);
        let mut parts = Vec::new();
        for i in 0..alternatives {
            if i > 0 {
                parts.push(self.add(ROLE_LABEL, "/", vec![]));
            }
            let k = self.add(ROLE_LABEL, "K", vec![]);
            parts.push(self.add(GENERIC, "", vec![k]));
        }
        let k = self.add(ROLE_LABEL, keys, parts);
        let row = self.add(ROLE_GROUPING, "", vec![tbox, k]);
        self.add(ROLE_LIST_ITEM, "", vec![row])
    }

    /// GROUPING(title) > GENERIC > [GENERIC > LABEL title, GENERIC > LIST].
    fn section(&mut self, title: &str, items: Vec<String>) -> String {
        let list = self.add(ROLE_LIST, "", items);
        let lbox = self.add(GENERIC, "", vec![list]);
        let mut kids = vec![];
        if !title.is_empty() {
            let l = self.add(ROLE_LABEL, title, vec![]);
            kids.push(self.add(GENERIC, "", vec![l]));
        }
        kids.push(lbox);
        let inner = self.add(GENERIC, "", kids);
        self.add(ROLE_GROUPING, title, vec![inner])
    }

    fn node(&self, n: &Node) -> Result<&(u32, String, Vec<String>), String> {
        self.nodes
            .get(&n.1)
            .ok_or_else(|| format!("UnknownObject {}", n.1))
    }
}

impl Tree for Fake {
    fn role(&self, n: &Node) -> Result<u32, String> {
        Ok(self.node(n)?.0)
    }
    fn name(&self, n: &Node) -> Result<String, String> {
        Ok(self.node(n)?.1.clone())
    }
    fn children(&self, n: &Node) -> Result<Vec<Node>, String> {
        Ok(self
            .node(n)?
            .2
            .iter()
            .map(|k| (":1.4".to_string(), k.clone()))
            .collect())
    }
}

fn node(id: &str) -> Node {
    (":1.4".into(), id.into())
}

/// An app whose window holds the dialog, with the section switcher (a
/// GROUPING of toggle buttons, no LIST) before the sections.
fn app(f: &mut Fake) -> (String, String) {
    let a = f.item("Open", "Return Ctrl+O", 2);
    let b = f.item("Close Window or Tab", "Ctrl+W", 1);
    let actions = f.section("Actions", vec![a, b]);
    let c = f.item("Cut", "Ctrl+X", 1);
    let untitled = f.section("", vec![c]);
    let d = f.item("Quit", "No Shortcut", 0);
    let app_section = f.section("App", vec![d]);
    let bl = f.add(ROLE_LABEL, "Actions", vec![]);
    let button = f.add(BUTTON, "Actions", vec![bl]);
    let switcher = f.add(ROLE_GROUPING, "", vec![button]);
    let page = f.add(GENERIC, "", vec![switcher, actions, untitled, app_section]);
    let dialog = f.add(ROLE_DIALOG, "Keyboard Shortcuts", vec![page]);
    let content = f.add(GENERIC, "", vec![]);
    let window = f.add(WINDOW, "Home", vec![content, dialog.clone()]);
    let root = f.add(75, "app", vec![window]);
    (root, dialog)
}

#[test]
fn the_dialog_is_found_under_the_app() {
    let mut f = Fake::default();
    let (root, dialog) = app(&mut f);
    assert_eq!(find_dialog(&f, &node(&root)), Ok(Some(node(&dialog))));
    let lone = f.add(75, "app", vec![]);
    assert_eq!(find_dialog(&f, &node(&lone)), Ok(None));
}

#[test]
fn sections_items_titles_and_keys_are_read_in_order() {
    let mut f = Fake::default();
    let (_, dialog) = app(&mut f);
    let shown = read_dialog(&f, &node(&dialog)).unwrap();
    let item = |title: &str, label: &str, alternatives| ShownItem {
        title: title.into(),
        label: label.into(),
        alternatives,
    };
    assert_eq!(
        shown,
        [
            ShownSection {
                title: "Actions".into(),
                items: vec![
                    item("Open", "Return Ctrl+O", 2),
                    item("Close Window or Tab", "Ctrl+W", 1)
                ],
            },
            ShownSection {
                title: "".into(),
                items: vec![item("Cut", "Ctrl+X", 1)],
            },
            ShownSection {
                title: "App".into(),
                items: vec![item("Quit", "No Shortcut", 0)],
            },
        ]
    );
}

#[test]
fn an_item_of_another_shape_fails_the_read() {
    let mut f = Fake::default();
    let good = f.item("Open", "Ctrl+O", 1);
    // A LIST_ITEM whose row has one child only.
    let t = f.add(ROLE_LABEL, "Odd", vec![]);
    let row = f.add(ROLE_GROUPING, "", vec![t]);
    let odd = f.add(ROLE_LIST_ITEM, "", vec![row]);
    let s = f.section("S", vec![good, odd]);
    let dialog = f.add(ROLE_DIALOG, "", vec![s]);
    let e = read_dialog(&f, &node(&dialog)).unwrap_err();
    assert!(
        e.starts_with("section 1 item 2: not a shortcuts item"),
        "{e}"
    );
    // The key is not a LABEL.
    let t = f.add(ROLE_LABEL, "T", vec![]);
    let keys = f.add(GENERIC, "Ctrl+T", vec![]);
    let row = f.add(ROLE_GROUPING, "", vec![t, keys]);
    let odd = f.add(ROLE_LIST_ITEM, "", vec![row]);
    let s = f.section("S", vec![odd]);
    let dialog = f.add(ROLE_DIALOG, "", vec![s]);
    assert!(read_dialog(&f, &node(&dialog)).is_err());
    // A LIST child that is not a LIST_ITEM.
    let stray = f.add(ROLE_LABEL, "x", vec![]);
    let s = f.section("S", vec![stray]);
    let dialog = f.add(ROLE_DIALOG, "", vec![s]);
    assert!(read_dialog(&f, &node(&dialog)).is_err());
}

#[test]
fn an_accessible_gone_mid_read_is_an_error_to_retry() {
    let mut f = Fake::default();
    let gone = "/gone".to_string();
    let dialog = f.add(ROLE_DIALOG, "", vec![gone]);
    let e = read_dialog(&f, &node(&dialog)).unwrap_err();
    assert!(e.contains("UnknownObject"), "{e}");
}

#[test]
fn a_cycle_or_a_huge_tree_is_bounded() {
    let mut f = Fake::default();
    let dialog = f.add(ROLE_DIALOG, "", vec![]);
    // A node that is its own child.
    f.nodes
        .insert("/loop".into(), (GENERIC, "".into(), vec!["/loop".into()]));
    f.nodes.get_mut(&dialog).unwrap().2.push("/loop".into());
    assert!(read_dialog(&f, &node(&dialog))
        .unwrap_err()
        .contains("more than"));
    let root = f.add(75, "", vec!["/loop".into()]);
    assert!(find_dialog(&f, &node(&root))
        .unwrap_err()
        .contains("more than"));
}
