//! F2 (gtk4-inject-r2): how one item of an untitled section votes
//! (`frame::votes`), each rule alone and in combination, and how a
//! section's votes decide (`untitled::decide`).

use super::*;
use crate::frame::roles::Role::{self, Edit, File, Help, View, Window};
use crate::frame::untitled::{decide, Reason, Target};
use crate::frame::votes::{verb_role, vote, votes, Rule, Vote};
use crate::gmenu::Target as GTarget;
use crate::menu::Toggle;

fn atspi(label: &str, action: &str) -> Item {
    Item::item(label).with_source(Source::AtspiAction {
        name: action.into(),
    })
}

#[test]
fn rule_2_the_conventional_key_of_a_file_edit_or_view_command() {
    for (accel, role) in [
        ("<Primary>o", File),
        ("<Primary>s", File),
        ("<Control><Shift>s", File),
        ("<Primary>p", File),
        ("Ctrl+P", File),
        ("<Primary>z", Edit),
        ("<Primary>c", Edit),
        ("<Primary>f", Edit),
        ("<Primary>a", Edit),
        ("<Primary>plus", View),
        ("<Primary>minus", View),
        ("<Primary>0", View),
        ("F11", View),
    ] {
        let item = gm("Frob", "doc.frob").with_accel(accel);
        assert_eq!(vote(&item), Some((role, Rule::Accel)), "{accel}");
    }
    // A keystroke source counts as the item's key too.
    assert_eq!(vote(&keys("Frob", "<Primary>p")), Some((File, Rule::Accel)));
    // Window's keys (next tab) and keys no convention names give no vote.
    for accel in [
        "<Primary>Page_Down",
        "F1",
        "<Primary><Alt>s",
        "<Alt>Return",
        "<Primary>q",
        "garbage<",
    ] {
        assert_eq!(
            vote(&gm("Frob", "doc.frob").with_accel(accel)),
            None,
            "{accel}"
        );
    }
}

#[test]
fn rule_3_the_frames_action_table_then_verbs() {
    // The frame's role table (whole names), every role it knows.
    for (action, role) in [
        ("doc.print", File),
        ("win.find", Edit),
        ("win.rotate-right", View),
        ("win.next-tab", Window),
        ("app.help", Help),
    ] {
        assert_eq!(
            vote(&atspi("Frob", action)),
            Some((role, Rule::Action)),
            "{action}"
        );
    }
    // Verbs, by a word of the last component.
    for (action, role) in [
        ("doc.digital-signing", File),
        ("doc.show-properties", File),
        ("win.export_pdf", File),
        ("doc.close-document", File),
        ("doc.save-copy-as", File),
        ("doc.redo-all", Edit),
        ("doc.select-page", Edit),
        ("doc.continuous", View),
        ("doc.dual-page", View),
        ("doc.dual-odd-left", View),
        ("doc.sizing-mode", View),
        ("win.toggle-sidebar-left", View),
        ("doc.zoomed", View),
        ("doc.page-layout", View),
        ("doc.opening-hours", File),
    ] {
        assert_eq!(
            vote(&atspi("Frob", action)),
            Some((role, Rule::Verb)),
            "{action}"
        );
    }
    // No verb: no vote (Papers' Right to Left, Loupe's Set as Background;
    // Loupe's Delete, `win.trash`, votes Edit since D-verbs: `verbs.rs`).
    for action in [
        "doc.rtl",
        "win.set-background",
        "doc.signal",
        "doc.printer",
        "doc.modeless",
    ] {
        assert_eq!(vote(&atspi("Frob", action)), None, "{action}");
    }
}

#[test]
fn verb_forms_and_the_first_verb_in_the_name() {
    for (action, role) in [
        ("x.sign", Some(File)),
        ("x.signs", Some(File)),
        ("x.signed", Some(File)),
        ("x.signing", Some(File)),
        ("x.closing", Some(File)),
        ("x.closed", Some(File)),
        ("x.closes", Some(File)),
        ("x.saving", Some(File)),
        ("x.pasted", Some(Edit)),
        ("x.ZOOM_IN_MORE", Some(View)),
        ("x.signal", None),
        ("x.closet", None),
        ("x.copies", None),
        ("x.", None),
        ("", None),
        ("x.--", None),
        // The first verb in the name wins: open (File) before sidebar.
        ("x.open-sidebar", Some(File)),
        ("x.sidebar-open", Some(View)),
        // Only the last component counts.
        ("print.frob", None),
    ] {
        assert_eq!(verb_role(action), role, "{action:?}");
    }
}

/// RB2-8: signing in, out or up is an account's, not a document's: no
/// File vote. A later verb in the name still counts; signing a document
/// still votes File; `select-account` is the contract's literal Edit.
#[test]
fn sign_in_out_and_up_are_no_verbs() {
    for (action, role) in [
        ("x.sign-in", None),
        ("x.sign-out", None),
        ("x.sign-up", None),
        ("x.sign_in", None),
        ("x.SIGN_OUT", None),
        ("x.signed-in", None),
        ("x.signing-out", None),
        ("x.signin", None),
        ("x.signout", None),
        ("x.signup", None),
        ("x.sign-out-and-save", Some(File)),
        ("x.sign-document", Some(File)),
        ("x.sign-inside", Some(File)),
        ("x.resign-in", None),
        ("x.select-account", Some(Edit)),
    ] {
        assert_eq!(verb_role(action), role, "{action:?}");
    }
}

/// `new` votes File, as New Window and New Tab sit in File on macOS. Yelp
/// names its New Window `win.yelp-window-new`, which the action table
/// (`new-window`) misses; without the verb its section tied Edit/File
/// and fell to View.
#[test]
fn new_is_a_file_verb() {
    for (action, role) in [
        ("win.yelp-window-new", Some(File)),
        ("x.new-folder", Some(File)),
        ("x.create-new", Some(File)),
        ("x.NEW_TAB", Some(File)),
        ("x.newer", None),
        ("x.renew", None),
        ("x.newline", None),
    ] {
        assert_eq!(verb_role(action), role, "{action:?}");
    }
}

#[test]
fn rule_4_a_stateful_item_votes_view() {
    let mut check = atspi("Frob", "doc.rtl");
    check.toggle = Some(Toggle::Check(false));
    assert_eq!(vote(&check), Some((View, Rule::State)));
    let mut radio = Item::item("Frob").with_source(Source::Gtk3Node { path: "/1".into() });
    radio.toggle = Some(Toggle::Radio(true));
    assert_eq!(vote(&radio), Some((View, Rule::State)));
    let choice = Item::item("Fit Width").with_source(Source::GMenu {
        action: "doc.fit".into(),
        target: Some(GTarget::string("w")),
    });
    assert_eq!(vote(&choice), Some((View, Rule::State)));
    let choice = Item::item("Ink").with_source(Source::GtkAction {
        name: "doc.eraser".into(),
        target: Some("false".into()),
    });
    assert_eq!(vote(&choice), Some((View, Rule::State)));
    // No state, no action: no vote.
    assert_eq!(vote(&Item::item("Plain")), None);
}

#[test]
fn the_first_rule_that_names_a_role_casts_the_one_vote() {
    // Accelerator before action: a File key on an Edit-verb action.
    assert_eq!(
        vote(&atspi("Frob", "doc.undo-thing").with_accel("<Primary>p")),
        Some((File, Rule::Accel))
    );
    // Action table before verbs, verbs before state.
    let mut toggle = atspi("Frob", "doc.print");
    toggle.toggle = Some(Toggle::Check(true));
    assert_eq!(vote(&toggle), Some((File, Rule::Action)));
    let mut toggle = atspi("Frob", "doc.copy-mode");
    toggle.toggle = Some(Toggle::Check(true));
    assert_eq!(vote(&toggle), Some((Edit, Rule::Verb)));
}

#[test]
fn votes_reach_into_submenus_and_skip_separators_and_builtins() {
    let items = vec![
        atspi("Sign", "doc.sign"),
        sep(),
        Item::builtin("fullscreen", "Fullscreen"),
        menu(
            "More",
            vec![atspi("Zoom", "doc.zoom-more"), Item::item("Plain")],
        ),
    ];
    let v = votes(&items);
    assert_eq!(
        v,
        [
            Vote {
                item: "Sign".into(),
                role: File,
                rule: Rule::Verb
            },
            Vote {
                item: "Zoom".into(),
                role: View,
                rule: Rule::Verb
            },
        ]
    );
}

fn v(role: Role) -> Vote {
    Vote {
        item: "x".into(),
        role,
        rule: Rule::Verb,
    }
}

#[test]
fn a_section_goes_to_its_majority_a_tie_or_nothing_to_view() {
    assert_eq!(decide(&[v(File)]), (Target::Menu(File), Reason::Majority));
    assert_eq!(
        decide(&[v(View), v(File), v(File)]),
        (Target::Menu(File), Reason::Majority)
    );
    assert_eq!(
        decide(&[v(Edit), v(Edit), v(File), v(View)]),
        (Target::Menu(Edit), Reason::Majority)
    );
    assert_eq!(decide(&[v(Help)]), (Target::Menu(Help), Reason::Majority));
    // Ties go to View, whichever roles tie and in whatever order.
    for tie in [
        vec![v(File), v(Edit)],
        vec![v(Edit), v(File)],
        vec![v(File), v(View)],
        vec![v(Window), v(Help), v(File), v(File), v(Help)],
    ] {
        assert_eq!(decide(&tie), (Target::Menu(View), Reason::Tie), "{tie:?}");
    }
    assert_eq!(decide(&[]), (Target::Menu(View), Reason::NoSignal));
}
