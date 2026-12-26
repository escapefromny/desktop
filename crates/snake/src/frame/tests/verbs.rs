//! D-verbs (gtk4-inject-r4 DV): `create` votes File, as `new` does;
//! `delete`, `trash`, `remove` and `clear` vote Edit, where macOS puts
//! Delete, Move to Trash and Clear. Their forms are `is_form_of`'s, as for
//! every other verb.

use super::*;
use crate::frame::roles::Role::{Edit, File};
use crate::frame::votes::{verb_role, vote, Rule};

fn atspi(label: &str, action: &str) -> Item {
    Item::item(label).with_source(Source::AtspiAction {
        name: action.into(),
    })
}

/// The real action names the dump found with no vote before D-verbs
/// (nm-connection-editor's New Connection, Calculator's Clear History,
/// Loupe's Delete), and other names with a new verb: each votes by rule 3's
/// verbs, not by the action table.
#[test]
fn the_new_verbs_vote_by_rule_3() {
    for (action, role) in [
        ("app.create", File),
        ("win.create-folder", File),
        ("win.trash", Edit),
        ("win.clear", Edit),
        ("win.delete-item", Edit),
        ("doc.remove-page", Edit),
        ("win.move-to-trash", Edit),
        ("win.clear-history", Edit),
    ] {
        assert_eq!(
            vote(&atspi("Frob", action)),
            Some((role, Rule::Verb)),
            "{action}"
        );
    }
    // `delete` alone was in the action table already: still rule 3's
    // action, not its verb.
    assert_eq!(
        vote(&atspi("Delete", "win.delete")),
        Some((Edit, Rule::Action))
    );
}

#[test]
fn each_new_verb_and_its_forms() {
    for (action, role) in [
        ("x.create", Some(File)),
        ("x.creates", Some(File)),
        ("x.created", Some(File)),
        ("x.creating", Some(File)),
        ("x.CREATE_TAB", Some(File)),
        ("x.delete", Some(Edit)),
        ("x.deletes", Some(Edit)),
        ("x.deleted", Some(Edit)),
        ("x.deleting", Some(Edit)),
        ("x.trash", Some(Edit)),
        ("x.trashes", Some(Edit)),
        ("x.trashed", Some(Edit)),
        ("x.trashing", Some(Edit)),
        ("x.remove", Some(Edit)),
        ("x.removes", Some(Edit)),
        ("x.removed", Some(Edit)),
        ("x.removing", Some(Edit)),
        ("x.clear", Some(Edit)),
        ("x.clears", Some(Edit)),
        ("x.cleared", Some(Edit)),
        ("x.clearing", Some(Edit)),
        ("x.clear_all", Some(Edit)),
    ] {
        assert_eq!(verb_role(action), role, "{action:?}");
    }
}

/// Words that start with a new verb but are no form of it (`is_form_of`
/// takes only `s`, `es`, `ed`, `ing`, and `d` after a final `e`), and words
/// that hold one inside: no vote.
#[test]
fn words_that_are_no_form_of_a_new_verb() {
    for action in [
        "x.clearance",
        "x.clearly",
        "x.removal",
        "x.remover",
        "x.trashcan",
        "x.trashy",
        "x.creator",
        "x.creation",
        "x.deletion",
        "x.creat",
        "x.delet",
        "x.recreate",
        "x.undelete",
        "x.unclear",
    ] {
        assert_eq!(verb_role(action), None, "{action:?}");
    }
}

/// `created-at` splits on `-` into `created` and `at`; `created` is a form
/// of `create`, so it votes File. Pinned as `is_form_of` decides it: a
/// past participle counts, whatever the name means.
#[test]
fn created_at_votes_file() {
    assert_eq!(verb_role("x.created-at"), Some(File));
    assert_eq!(verb_role("x.date-created"), Some(File));
}

/// The first verb in the name still decides, old or new.
#[test]
fn the_first_verb_in_the_name_decides_with_the_new_verbs() {
    for (action, role) in [
        ("x.clear-and-save", Edit),
        ("x.save-and-clear", File),
        ("x.create-new", File),
        ("x.new-trash", File),
        ("x.delete-copy", Edit),
        ("x.zoom-clear", crate::frame::roles::Role::View),
    ] {
        assert_eq!(verb_role(action), Some(role), "{action:?}");
    }
}
