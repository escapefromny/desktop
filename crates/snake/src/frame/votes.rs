//! How one item of an untitled section votes for a frame menu
//! (gtk4-inject-r2 F2; the section's decision is `untitled`).
//!
//! Each leaf casts at most one vote: the first of these rules, in order,
//! that names a role for it.
//!
//! 2. `accel`: the accelerator it shows is the conventional key of a File,
//!    Edit or View command in the layout table (`layout::table`: Ctrl+O,
//!    Ctrl+S, Ctrl+P are File; Ctrl+Z, Ctrl+C, Ctrl+F, Ctrl+A are Edit;
//!    Ctrl+plus, Ctrl+minus, Ctrl+0, F11 are View).
//! 3. `action`: its action name is in the frame's role table
//!    (`roles::action_role`, which places whole menus too), else
//!    `verb`: a word of the action name's last component, split on `-`,
//!    `_` and `.`, is one of [`VERBS`] (or that verb with `s`, `es`, `ed`
//!    or `ing`, a final `e` dropped before `ing`/`ed`: `signing` is
//!    `sign`). The first such word in the name decides. `sign-in`,
//!    `sign-out` and `sign-up` are no verb (an account's, RB2-8).
//! 4. `state`: the item is stateful (a check or radio toggle, or an action
//!    with a target, one choice of a radio group): View.
//!
//!    What rule 4 sees depends on the source and the moment (RB2-2, a
//!    known gap; `todo.md`, "rule 4"). A target is in the menu itself, so
//!    a radio choice votes View everywhere. A boolean toggle has no target
//!    and is only known by its action's state: a `.ui` gives no state, so
//!    a harvested toggle (step 4, and `snake dump --placements`) casts no
//!    rule-4 vote; a GMenu source (gtk4-menus, an exported menubar) has
//!    states only when a menu opens (`DescribeAll` on Open,
//!    `daemon::frame_source`), so its toggles vote View in the frame built
//!    on Open and not in the one built on Focus. A GTK3 (AT-SPI) GtkMenu's
//!    check and radio items have their checkmark from the read and vote at
//!    both; a GTK3 popover's never expose one (`atspi::gtk3`), so they
//!    cast no rule-4 vote. In a section with no other vote the result is
//!    the same (rule 5: View); a section mixing toggles with one verb can
//!    land differently.
//!
//! An item none of them names casts no vote. Rule 1 (an app-level
//! command leaves its section for the frame's place for it, item by
//! item, before the vote) and rule 5 (no signal: View) are in
//! `untitled`.

use super::keys::{normalize_accel, shown_keystroke};
use super::roles::{action_role, Role};
use crate::layout::table::TABLE;
use crate::menu::{Item, Kind};

/// Which rule cast a vote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    Accel,
    Action,
    Verb,
    State,
}

impl Rule {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Rule::Accel => "accel",
            Rule::Action => "action",
            Rule::Verb => "verb",
            Rule::State => "state",
        }
    }
}

/// One item's vote.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vote {
    /// The item's label, for the report.
    pub(crate) item: String,
    pub(crate) role: Role,
    pub(crate) rule: Rule,
}

/// Action-name verbs and the role each votes for (rule 3). `create` is
/// File, as `new` is; `delete`, `trash`, `remove` and `clear` are Edit,
/// where macOS puts Delete, Move to Trash and Clear (D-verbs).
pub(crate) const VERBS: &[(Role, &[&str])] = &[
    (
        Role::File,
        &[
            "new",
            "create",
            "print",
            "save",
            "open",
            "properties",
            "close",
            "sign",
            "export",
        ],
    ),
    (
        Role::Edit,
        &[
            "undo", "redo", "copy", "paste", "find", "select", "delete", "trash", "remove", "clear",
        ],
    ),
    (
        Role::View,
        &[
            "zoom",
            "sidebar",
            "fullscreen",
            "mode",
            "continuous",
            "dual",
            "layout",
        ],
    ),
];

/// The votes of the leaves under `items`, at any depth, in order.
pub(crate) fn votes(items: &[Item]) -> Vec<Vote> {
    let mut out = vec![];
    for item in items {
        match item.kind {
            Kind::Submenu => out.extend(votes(&item.children)),
            Kind::Item => out.extend(vote(item).map(|(role, rule)| Vote {
                item: item.label.clone(),
                role,
                rule,
            })),
            _ => {}
        }
    }
    out
}

/// The role `item` votes for, and by which rule.
pub(crate) fn vote(item: &Item) -> Option<(Role, Rule)> {
    let action = item.action_name();
    accel_role(item)
        .map(|r| (r, Rule::Accel))
        .or_else(|| action.and_then(action_role).map(|r| (r, Rule::Action)))
        .or_else(|| action.and_then(verb_role).map(|r| (r, Rule::Verb)))
        .or_else(|| stateful(item).then_some((Role::View, Rule::State)))
}

/// Rule 2: the File, Edit or View command whose conventional key the item
/// shows.
fn accel_role(item: &Item) -> Option<Role> {
    let shown = normalize_accel(shown_keystroke(item)?)?;
    TABLE
        .iter()
        .filter(|e| matches!(e.role, Role::File | Role::Edit | Role::View) && !e.accel.is_empty())
        .find(|e| normalize_accel(e.accel).as_ref() == Some(&shown))
        .map(|e| e.role)
}

/// Rule 3's verbs: the role of the first word of the action's last
/// component that is one of [`VERBS`]. `sign` followed by `in`, `out` or
/// `up` is an account's (`sign-in`, `signed-out`), not a verb (RB2-8);
/// `signin`, `signout` and `signup` are no form of `sign` either.
pub(crate) fn verb_role(action: &str) -> Option<Role> {
    let name = action.rsplit('.').next().unwrap_or(action).to_lowercase();
    let words: Vec<&str> = name.split(['-', '_']).filter(|w| !w.is_empty()).collect();
    words.iter().enumerate().find_map(|(i, word)| {
        let account = is_form_of(word, "sign") && matches!(words.get(i + 1), Some(&("in" | "out" | "up")));
        if account {
            return None;
        }
        VERBS
            .iter()
            .find(|(_, verbs)| verbs.iter().any(|v| is_form_of(word, v)))
            .map(|(role, _)| *role)
    })
}

/// `word` is `verb`, or `verb` with `s`, `es`, `ed` or `ing`; a final `e`
/// is dropped before `ed` and `ing` (`closing`, `closed`).
fn is_form_of(word: &str, verb: &str) -> bool {
    let Some(rest) = word.strip_prefix(verb).or_else(|| {
        verb.strip_suffix('e')
            .and_then(|stem| word.strip_prefix(stem))
    }) else {
        return false;
    };
    let full = word.starts_with(verb);
    match rest {
        "" => full,
        "s" | "es" => full,
        "ed" | "ing" => true,
        "d" => full && verb.ends_with('e'),
        _ => false,
    }
}

/// Rule 4: a check or radio item, or one choice of an action's (a target).
fn stateful(item: &Item) -> bool {
    item.toggle.is_some() || item.action_target().is_some()
}
