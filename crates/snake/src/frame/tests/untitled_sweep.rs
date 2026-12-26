//! F2 (gtk4-inject-r2): an exhaustive sweep over generated sources. For
//! every app name, menu label (empty, mnemonic-only, the app's name in
//! several spellings, other labels), source tag and content shape, alone
//! and in pairs: no top-level other than AppName is ever labelled with the
//! app's name or with nothing, and every item of an untitled menu is
//! still on the bar exactly once.

use super::*;
use crate::frame::build_traced;
use crate::frame::keys::normalize_label;
use crate::menu::{MenuRole, Toggle};

const APPS: &[&str] = &["Foo", "Document Viewer", ""];

fn labels_for(app: &str) -> Vec<String> {
    let mut out: Vec<String> = ["", " ", "_", "Tools", "File", "_Edit", "Untitled"]
        .map(String::from)
        .to_vec();
    if !app.is_empty() {
        out.extend([
            app.to_string(),
            format!("_{app}"),
            app.to_uppercase(),
            format!(" {app}… "),
        ]);
    }
    out
}

const ROLES: &[Option<MenuRole>] = &[
    None,
    Some(MenuRole::Own),
    Some(MenuRole::Untitled { primary: false }),
    Some(MenuRole::Untitled { primary: true }),
    Some(MenuRole::App),
    Some(MenuRole::File),
];

/// One leaf of each kind the rules tell apart, labelled uniquely by `tag`.
fn leaves(tag: &str) -> Vec<Item> {
    let mut toggle = gm(&format!("Toggle{tag}"), "doc.rtl");
    toggle.toggle = Some(Toggle::Check(true));
    vec![
        gm(&format!("Sign{tag}"), "doc.digital-signing"),
        keys(&format!("Print{tag}"), "<Primary>p"),
        Item::item(&format!("Plain{tag}")),
        toggle,
        gm(&format!("Zoom{tag}"), "doc.zoom-in"),
    ]
}

/// Contents: every one- and two-section menu over `leaves`, and one with
/// the app's About.
fn contents(tag: &str) -> Vec<Vec<Item>> {
    let l = leaves(tag);
    let mut out: Vec<Vec<Item>> = l.iter().map(|a| vec![a.clone()]).collect();
    for a in &l {
        for b in &l {
            if a.label != b.label {
                out.push(vec![a.clone(), sep(), b.clone()]);
            }
        }
    }
    out.push(vec![l[0].clone(), sep(), gm("About", "app.about")]);
    out
}

fn source(label: &str, role: Option<MenuRole>, children: Vec<Item>) -> Item {
    Item {
        role,
        ..menu(label, children)
    }
}

/// The invariants for one frame built from `menus` for `app`.
fn check(app: &str, menus: Vec<Item>) {
    let what = || {
        format!(
            "{app:?} {:?}",
            menus.iter().map(|m| (&m.label, m.role)).collect::<Vec<_>>()
        )
    };
    let input = FrameInput {
        app_name: app.into(),
        menus: menus.clone(),
        ..FrameInput::default()
    };
    let (f, _) = build_traced(&input);
    for m in f.menus.iter().filter(|m| m.key != "app") {
        let label = normalize_label(&m.label);
        assert!(!label.is_empty(), "{}: {} has no label", what(), m.key);
        assert!(
            label != normalize_label(app),
            "{}: {} is labelled {:?}",
            what(),
            m.key,
            m.label
        );
    }
    // Every item of an untitled menu, About aside, is on the bar once.
    for m in menus
        .iter()
        .filter(|m| crate::frame::untitled::is_untitled(m, app))
    {
        for leaf in m
            .children
            .iter()
            .filter(|c| c.is_leaf() && c.label != "About")
        {
            let n = f
                .menus
                .iter()
                .flat_map(|fm| &fm.items)
                .filter(|i| i.label == leaf.label)
                .count();
            assert_eq!(n, 1, "{}: {:?}", what(), leaf.label);
        }
    }
}

#[test]
fn no_top_level_is_ever_labelled_with_the_app_name_one_menu() {
    let mut cases = 0;
    for app in APPS {
        for label in labels_for(app) {
            for role in ROLES {
                for children in contents("") {
                    check(app, vec![source(&label, *role, children)]);
                    cases += 1;
                }
            }
        }
    }
    assert!(cases > 3000, "{cases}");
}

#[test]
fn no_top_level_is_ever_labelled_with_the_app_name_two_menus() {
    let mut cases = 0;
    for app in APPS {
        let labels = labels_for(app);
        for a in &labels {
            for b in &labels {
                for ra in ROLES {
                    for rb in ROLES {
                        let first = source(
                            a,
                            *ra,
                            vec![
                                gm("SignA", "doc.digital-signing"),
                                sep(),
                                Item::item("PlainA"),
                            ],
                        );
                        let second = source(
                            b,
                            *rb,
                            vec![
                                gm("ZoomB", "doc.zoom-in"),
                                sep(),
                                keys("PrintB", "<Primary>p"),
                            ],
                        );
                        check(app, vec![first, second]);
                        cases += 1;
                    }
                }
            }
        }
    }
    assert!(cases > 5000, "{cases}");
}
