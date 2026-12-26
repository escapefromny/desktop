//! F2 (gtk4-inject-r2): Papers' untitled sections. Papers 50.2 (Document
//! Viewer) shows its document menu from a header-bar button that is not
//! its primary menu; three of that menu's sections have no role of their
//! own (Sign Digitally; the four layout toggles; Document Properties).
//! They used to become a second top-level menu labelled "Document Viewer".
//! An untitled menu is never a top-level: each section is placed by vote
//! (`frame::untitled`). Fixture: `tests/fixtures/harvest/papers-50`,
//! trimmed from the installed binary's `.ui`.

use super::*;
use crate::resolve::harvested::Harvested;
use crate::resolve::layout_menus;

pub(super) fn fixture(name: &str) -> String {
    let p = format!(
        "{}/tests/fixtures/harvest/papers-50/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

pub(super) const NAME: &str = "Document Viewer";

pub(super) fn papers() -> Harvested {
    let d = draft_of(&[
        ("/org/gnome/papers/ui/window.ui", fixture("window.ui")),
        (
            "/org/gnome/papers/ui/document-view.ui",
            fixture("document-view.ui"),
        ),
    ]);
    Harvested::from_draft(&d)
}

pub(super) fn papers_frame() -> Frame {
    let h = papers();
    frame::build(&FrameInput {
        app_name: NAME.into(),
        menus: h.menus.clone(),
        layout: layout_menus(Some(&h), None),
        homepage: None,
        ..FrameInput::default()
    })
}

fn menu_labels(f: &Frame, key: &str) -> Vec<String> {
    labels(
        &f.menus
            .iter()
            .find(|m| m.key == key)
            .unwrap_or_else(|| panic!("no {key} in {:?}", f.keys()))
            .items,
    )
}

/// The run of `wanted` labels in `items`, set apart by separators (or the
/// menu's ends) on both sides: a section of its own.
fn has_section(items: &[String], wanted: &[&str]) -> bool {
    items.windows(wanted.len()).enumerate().any(|(i, w)| {
        let before = i == 0 || items[i - 1] == "—";
        let after = items.get(i + wanted.len()).is_none_or(|l| l == "—");
        w.iter().zip(wanted).all(|(a, b)| a == b) && before && after
    })
}

#[test]
fn papers_untitled_sections_are_placed_by_vote_not_a_menu_named_for_the_app() {
    let f = papers_frame();
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert!(
        f.menus.iter().all(|m| m.key == "app" || m.label != NAME),
        "{:?}",
        f.menus.iter().map(|m| &m.label).collect::<Vec<_>>()
    );

    let file = menu_labels(&f, "file");
    assert!(has_section(&file, &["Sign Digitally…"]), "{file:?}");
    assert!(has_section(&file, &["Document Properties"]), "{file:?}");
    let view = menu_labels(&f, "view");
    assert!(
        has_section(
            &view,
            &[
                "Continuous",
                "Dual",
                "Odd Pages Left",
                "Right to Left Document"
            ]
        ),
        "{view:?}"
    );
    // Each exactly once in the whole bar.
    for label in [
        "Sign Digitally…",
        "Continuous",
        "Dual",
        "Odd Pages Left",
        "Right to Left Document",
        "Document Properties",
    ] {
        let n = f
            .menus
            .iter()
            .flat_map(|m| &m.items)
            .filter(|i| i.label == label)
            .count();
        assert_eq!(n, 1, "{label}");
    }
}

#[test]
fn papers_placed_items_keep_their_sources_and_provenance() {
    let f = papers_frame();
    let sign = find(&f, "Sign Digitally…");
    assert_eq!(sign.sources, [atspi("doc.digital-signing")]);
    assert!(
        sign.provenance.starts_with("harvest "),
        "{}",
        sign.provenance
    );
    assert!(
        sign.provenance.contains("document-view.ui"),
        "{}",
        sign.provenance
    );
    let properties = find(&f, "Document Properties");
    assert_eq!(properties.sources, [atspi("doc.show-properties")]);
    assert!(properties.provenance.contains("document-view.ui"));
}
