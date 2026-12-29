//! Building the frame from a source's menus: role detection, dedupe by
//! canonical key, baselines, and the merge.

use super::dedupe::{dedupe, Deduped};
use std::collections::HashMap;

use super::keys::{self, dedupe_key, normalize_accel, shown_keystroke, Baseline};
use super::roles::{self, Role};
use super::untitled::{is_untitled, place, rule_1, Placement, Target};
use super::{placeholder, tidy, Convention, Frame, FrameInput, FrameMenu};
use crate::menu::{Item, Kind, MenuRole, Source};
use crate::model::strip_mnemonic;

/// Builds the frame. Every frame menu is present, and one with no items
/// shows a disabled placeholder row (R2-2); a
/// source menu with a role merges into that frame menu; an untitled one
/// is placed section by section (`untitled`); the rest become app menus
/// between View and Window, in the source's order. Items at the source's
/// top level, outside any menu, go to AppName.
pub(crate) fn build(input: &FrameInput) -> Frame {
    build_traced(input).0
}

/// [`build`], with where each untitled section went and why.
pub(crate) fn build_traced(input: &FrameInput) -> (Frame, Vec<Placement>) {
    // Each standard command once: the app's item for it moves to the
    // frame's place, true duplicates go, everything else stays put. Loose
    // top-level items (an old-style GTK app menu, a dbusmenu root holding
    // items) are offered too, so their About, Preferences and Quit land in
    // AppName; what else is left of them goes to AppName after those.
    // L1's menus come after the app's, so the app's items win among equals.
    let all: Vec<Item> = input.menus.iter().chain(&input.layout).cloned().collect();
    let known = input.convention == Convention::Gtk;
    let Deduped { mut claimed, remaining: mut rest, won_at } = dedupe(&all, known);
    // An untitled menu has no role of its own: rule 1 takes its app-level
    // commands to their places, then its sections are placed (`untitled`).
    let untitled_at: Vec<bool> = all.iter().map(|m| m.kind == Kind::Submenu && is_untitled(m, &input.app_name)).collect();
    let mut trace: Vec<Placement> = vec![];
    for (n, t) in (0..all.len()).filter(|&t| untitled_at[t]).enumerate() {
        let slots = moved_from(&all[t], t, &won_at);
        rest[t] = rule_1(&all[t], std::mem::take(&mut rest[t]), n, &slots, &mut claimed, &mut trace);
    }
    let taken = shown_keystrokes(rest.iter().flatten());
    let mut sources: Vec<&Item> = vec![];
    let mut untitled: Vec<bool> = vec![];
    let mut remaining: Vec<Vec<Item>> = vec![];
    let mut loose: Vec<Item> = vec![];
    for ((entry, kept), u) in all.iter().zip(rest).zip(untitled_at) {
        if entry.role == Some(MenuRole::App) {
            // A menu tagged for AppName (curated): its items, set apart.
            loose.push(Item::separator());
            loose.extend(kept);
            loose.push(Item::separator());
        } else if entry.kind == Kind::Submenu {
            sources.push(entry);
            untitled.push(u);
            remaining.push(kept);
        } else {
            loose.extend(kept);
        }
    }
    // A tagged menu's role is the tag. The other app menus' roles depend
    // on where each sits among the app's menus only (App-tagged menus never
    // enter `sources`); an L1 menu's role is the one its label names.
    let layout = input.layout.iter().filter(|m| m.kind == Kind::Submenu && m.role != Some(MenuRole::App)).count();
    let count = sources.len() - layout;
    let roles: Vec<Option<Role>> = sources
        .iter()
        .enumerate()
        .map(|(i, m)| match m.role {
            _ if untitled[i] => None,
            Some(tag) => roles::tagged(tag),
            None if i < count => roles::detect(m, i, count),
            None => roles::label_role(&m.label),
        })
        .collect();
    let mut placed: Vec<(Target, Vec<Item>)> = vec![];
    for (n, (i, m)) in sources.iter().enumerate().filter(|(i, _)| untitled[*i]).enumerate() {
        for (items, placement) in place(m, &remaining[i], n) {
            placed.push((placement.target, items));
            trace.push(placement);
        }
    }
    // Each menu's items rule 1 moved, then its sections.
    trace.sort_by_key(|p| p.menu);

    // A role's items: every source menu with that role, in order, a
    // separator between them. The frame menu keeps its own name: a merged
    // menu never renames it (design.md, K1-3), so the bar always shows
    // File, Edit, View, Window and Help.
    let merged = |role: Role| -> Vec<Item> {
        let mut items = vec![];
        for i in (0..sources.len()).filter(|&i| roles[i] == Some(role)) {
            items.push(Item::separator());
            items.extend(remaining[i].iter().cloned());
        }
        // Then the untitled sections placed here, each set apart.
        for (_, section) in placed.iter().filter(|(t, _)| *t == Target::Menu(role)) {
            items.push(Item::separator());
            items.extend(section.iter().cloned());
        }
        items
    };
    let app_name = &input.app_name;
    let mut app = vec![];
    for key in [keys::ABOUT, keys::UPDATES, keys::PREFERENCES] {
        if let Some(item) = claimed.remove(key) {
            app.push(item);
        }
    }
    let own_shortcuts = claimed.remove(keys::SHORTCUTS).map(shortcuts);
    // Quit is always the shell's builtin (R3-3): its key is the binding
    // cabbie's Cmd-Q reaches, and it asks the app to quit through the
    // app's own quit action. The app's quit item merges into it (dedupe
    // leaves no other Quit) and is not shown.
    claimed.remove(keys::QUIT);
    // A keystroke baseline is a guess: only for an app known to use the
    // convention. With none, the app's own item for the command still
    // takes the place.
    let baseline = |key: &str, label: &str| known.then(|| baseline(key, label));
    let mut slot = |key: &'static str, baseline: Option<Item>| match (claimed.remove(key), baseline) {
        (Some(app), Some(baseline)) => Some(replace(app, baseline, &taken)),
        (app, baseline) => app.or(baseline),
    };
    app.push(Item::separator());
    app.extend(loose);
    app.push(Item::separator());
    app.push(Item::builtin("hide-app", &format!("Hide {app_name}")));
    app.push(Item::builtin("hide-others", "Hide Others"));
    app.push(Item::builtin("show-all", "Show All"));
    app.push(Item::builtin("app-extension", ""));
    app.push(Item::separator());
    app.push(Item::builtin("quit-app", "Quit"));

    // Close Window: the keystroke for a known app; otherwise the shell
    // closes the window itself, which needs no guess (Brandon, R2-2).
    let close = match known {
        true => baseline(keys::CLOSE_WINDOW, "Close Window"),
        false => Some(Item::builtin("close-window", "Close Window").with_provenance("baseline")),
    };
    let mut file = merged(Role::File);
    file.push(Item::separator());
    file.extend(slot(keys::CLOSE_WINDOW, close));

    let edit_app = merged(Role::Edit);
    let mut edit: Vec<Item> = vec![];
    edit.extend(slot(keys::UNDO, baseline(keys::UNDO, "Undo")));
    edit.extend(slot(keys::REDO, baseline(keys::REDO, "Redo")));
    edit.push(Item::separator());
    edit.extend(slot(keys::CUT, baseline(keys::CUT, "Cut")));
    edit.extend(slot(keys::COPY, baseline(keys::COPY, "Copy")));
    edit.extend(slot(keys::PASTE, baseline(keys::PASTE, "Paste")));
    edit.extend(slot(keys::SELECT_ALL, baseline(keys::SELECT_ALL, "Select All")));
    edit.extend(edit_app);

    let mut view = merged(Role::View);
    view.push(Item::separator());
    view.extend(slot(keys::FULLSCREEN, Some(Item::builtin("fullscreen", "Fullscreen").with_provenance("baseline"))));

    let window_app = merged(Role::Window);
    let mut window = vec![Item::builtin("window-management", "")];
    window.extend(window_app);

    let help_app = merged(Role::Help);
    let mut help: Vec<Item> = own_shortcuts.into_iter().collect();
    help.extend(slot(keys::HELP, baseline(keys::HELP, "Help")));
    if let Some(url) = &input.homepage {
        help.push(Item::item("Homepage").with_source(Source::Url(url.clone())).with_provenance("metainfo"));
    }
    help.extend(help_app);

    let mut menus = vec![
        menu("app", app_name, app),
        menu("file", Role::File.english(), file),
        menu("edit", Role::Edit.english(), edit),
        menu("view", Role::View.english(), view),
    ];
    let mut others = 0;
    for (i, src) in sources.iter().enumerate() {
        if roles[i].is_some() || untitled[i] {
            continue;
        }
        let items = tidy(remaining[i].clone());
        if items.is_empty() {
            continue;
        }
        menus.push(menu(&format!("other:{others}"), strip_mnemonic(&src.label).trim(), items));
        others += 1;
    }
    menus.push(menu("window", Role::Window.english(), window));
    menus.push(menu("help", Role::Help.english(), help));
    (Frame { menus }, trace)
}

/// The standard commands whose winners dedupe took from the direct
/// children of `entry`, the `t`th top-level entry, in its order.
fn moved_from(entry: &Item, t: usize, won_at: &HashMap<&'static str, (usize, usize)>) -> Vec<&'static str> {
    let at = |c: usize, key: &&'static str| won_at.get(key) == Some(&(t, c));
    entry.children.iter().enumerate().filter_map(|(c, child)| dedupe_key(child).filter(|k| at(c, k))).collect()
}

fn menu(key: &str, label: &str, items: Vec<Item>) -> FrameMenu {
    let mut items = tidy(items);
    if items.is_empty() {
        items.push(placeholder());
    }
    FrameMenu {
        key: key.into(),
        label: label.into(),
        items,
    }
}

/// A baseline item: a standard keystroke that works in nearly any app.
fn baseline(key: &str, label: &str) -> Item {
    let Baseline::Keys(accel) = keys::baseline_of(key) else {
        unreachable!("{key} has no keystroke baseline")
    };
    Item::keys(label, accel).with_provenance("baseline")
}

/// The app's own item in the baseline's place (a known app's: an unknown
/// app's item keeps its own sources only): its label, sources, state
/// and own accelerator, with the baseline's keystroke kept as a fallback
/// source for when the app's own source is missing. That keystroke is not
/// the app's accelerator, so it is shown only when it runs the item (R2-1).
/// The baseline's
/// keystroke may run a different command in that app, so there is no
/// fallback when the item shows a keystroke of its own other than the
/// baseline's, however it matched (K1-10), nor when it shows none and
/// another app item in the frame shows the baseline's (L1-2: Text Editor's
/// Close Tab is Ctrl+W, so Close Window gets neither shown nor run by it).
fn replace(app: Item, baseline: Item, taken: &[Accel]) -> Item {
    let mut item = app;
    if let Some(keystroke) = baseline.keystroke() {
        let own = shown_keystroke(&item).and_then(normalize_accel);
        let wanted = normalize_accel(keystroke);
        let elsewhere = own.is_none() && wanted.as_ref().is_some_and(|w| taken.contains(w));
        if (own.is_some() && own != wanted) || elsewhere {
            return item;
        }
        if item.keystroke() != Some(keystroke) {
            item.sources.push(Source::Keys {
                accel: keystroke.into(),
            });
        }
    }
    item
}

/// The app's own Keyboard Shortcuts item. The frame has none of its own
/// (R2-2); an item backed by the app's action is run by that action only,
/// never by a keystroke fallback. An item with no action (a curated
/// keystroke item, a dbusmenu item) is the app's own way to run it.
fn shortcuts(mut item: Item) -> Item {
    if item.action_name().is_some() {
        item.sources.retain(|s| !matches!(s, Source::Keys { .. }));
    }
    item
}

type Accel = (Vec<&'static str>, String);

/// The keystrokes shown by the leaves under `items`, at any depth.
fn shown_keystrokes<'a>(items: impl Iterator<Item = &'a Item>) -> Vec<Accel> {
    let mut out = vec![];
    for item in items {
        if item.kind == Kind::Submenu {
            out.extend(shown_keystrokes(item.children.iter()));
        } else if item.is_leaf() {
            out.extend(shown_keystroke(item).and_then(normalize_accel));
        }
    }
    out
}
