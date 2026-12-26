//! Nested-shell integration tests of the menu selection rule (F1) with a
//! Files-shaped libadwaita fixture (support/files_fixture.js): only the
//! primary menu and the menu buttons that sit directly in the window's
//! header bars and toolbars are exported; a context menu, a menu button in
//! a popover or in search UI, and one in the content never are, nor do
//! their actions get proxies, whatever maps or changes. A menu without a
//! label is exported with the untitled mark, never an invented label.
//!
//! Ignored by default (nested headless gnome-shell, gjs with libadwaita
//! 1, dbus-daemon, gdbus). Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test files_shaped -- --ignored --test-threads=1

mod support;

use support::files::{self, act, launch, win_actions};
use support::fixture::{Top, mark, menus, top_dicts, top_items};
use support::{Session, wait_for};

/// What only the excluded popovers and buttons show.
const EXCLUDED: [&str; 8] = [
    "pathbar.open-item-new-window",
    "pathbar.open-item-new-tab",
    "pathbar.properties",
    "search.time-type-changed",
    "app.popover-header",
    "app.search-filter",
    "app.content-menu",
    "Anytime",
];

fn want(label: &str, role: Option<&str>) -> Top {
    Top {
        label: label.into(),
        source: Some(mark()),
        role: role.map(Into::into),
    }
}

/// No exported label is invented ("Context Menu", "Menu N").
fn no_invented_labels(top: &[Top]) {
    for t in top {
        let rest = t.label.strip_prefix("Menu ");
        assert!(
            t.label != "Context Menu" && !rest.is_some_and(|r| r.parse::<u32>().is_ok()),
            "invented label {:?} in {top:?}",
            t.label
        );
    }
}

/// Nothing of the excluded menus in the export, and no proxy for them.
fn nothing_excluded(s: &Session) {
    let all = menus(s, files::ID, files::MENUBAR);
    for x in EXCLUDED {
        assert!(!all.contains(x), "{x} exported: {all}");
    }
    assert!(!all.contains("Context Menu"), "{all}");
    let actions = win_actions(s);
    for group in ["efny.pathbar.", "efny.search."] {
        assert!(!actions.contains(group), "{group} proxy made: {actions}");
    }
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn files_exports_the_primary_and_header_bar_menus_only() {
    let s = Session::up("files");
    let app = launch(&s, "files", &[], true);
    assert_eq!(s.window_of(app.pid).menubar, files::MENUBAR);
    // The primary first, then widget order: a header bar's end box lists
    // the last pack_end first (the untitled button, then Arrange).
    let top = top_items(&s, files::ID, files::MENUBAR);
    assert_eq!(
        top,
        [
            want("Files Fixture", Some("app")),
            want("", Some("untitled")),
            want("Arrange", None),
        ],
        "{}",
        app.module()
    );
    no_invented_labels(&top);
    // The untitled one has no label attribute at all.
    let dicts = top_dicts(&s, files::ID, files::MENUBAR);
    assert!(!dicts[1].contains("'label'"), "{}", dicts[1]);
    assert!(dicts[0].contains("'label'") && dicts[2].contains("'label'"));
    let all = menus(&s, files::ID, files::MENUBAR);
    for action in [
        "app.about",
        "win.sort",
        "app.reload",
        "win.efny.more.show-hidden",
    ] {
        assert!(
            all.contains(&format!("'action': <'{action}'>")),
            "{action}: {all}"
        );
    }
    nothing_excluded(&s);
    // Each excluded menu button for its own reason (the context popover is
    // not a menu button: never even looked at).
    for (label, why) in [
        ("None", "in a popover or dialog"),
        ("Some(\"Popover Header\")", "in a popover or dialog"),
        ("Some(\"Search Filter\")", "in search UI"),
        ("Some(\"Content Menu\")", "not in a header bar or toolbar"),
    ] {
        let line = format!("not exported: menu button {label} ({why})");
        assert!(app.module().contains(&line), "{line}:\n{}", app.module());
    }

    // The proxy of the untitled menu reaches the app.
    s.call(
        files::ID,
        files::WIN,
        "org.gtk.Actions.Activate",
        &["efny.more.show-hidden", "[]", "{}"],
    )
    .unwrap();
    assert!(
        app.wait_output("FILES ACTIVATED more.show-hidden", 5),
        "{}",
        app.output()
    );

    // The excluded popovers map, the nested button gets a new model: none
    // of that is exported, then or at the next refill.
    act(&s, &app, "test-popup-context", "POPUP context");
    act(&s, &app, "test-popdown-all", "POPDOWN");
    act(&s, &app, "test-popup-search", "POPUP search");
    act(&s, &app, "test-popup-nested", "POPUP nested");
    act(&s, &app, "test-nested-model", "NESTED-MODEL-SET");
    act(&s, &app, "test-popdown-all", "POPDOWN");
    act(&s, &app, "test-mutate", "MUTATED");
    let refilled = || {
        menus(&s, files::ID, files::MENUBAR)
            .contains("'label': <'By _Size'>")
            .then_some(())
    };
    assert!(wait_for(5, refilled).is_some(), "{}", app.module());
    let top = top_items(&s, files::ID, files::MENUBAR);
    assert_eq!(top.len(), 3, "{top:?}");
    no_invented_labels(&top);
    nothing_excluded(&s);
    assert!(app.alive());
    assert!(!app.output().contains("CRITICAL"), "{}", app.output());
    assert!(!app.module().contains("PANIC"), "{}", app.module());
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn toolbar_view_bars_and_action_bars_are_toolbars() {
    let s = Session::up("toolbars");
    let app = launch(&s, "toolbars", &[("FILES_TOOLBARS", "1")], true);
    let top = top_items(&s, files::ID, files::MENUBAR);
    let labels: Vec<&str> = top.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Files Fixture", "", "Arrange", "Bar Menu", "Tools"],
        "{}",
        app.module()
    );
    assert!(top.iter().all(|t| t.source == Some(mark())), "{top:?}");
    no_invented_labels(&top);
    nothing_excluded(&s);
    assert!(app.alive());
}

/// Review R-A: RA2-1 (an open-menu-symbolic button in the content is not
/// the main menu and takes nothing from the primary one), RA2-3 (a hidden
/// stack page's header bar is exported only while the page shows), RA2-4
/// (a container type with `Search` in its name is not search UI) and RA2-5
/// (a split button's menu is labelled by the split button).
#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn edges_primary_wins_split_buttons_and_stack_pages() {
    let s = Session::up("edges");
    let app = launch(&s, "edges", &[("FILES_EDGES", "1")], true);
    let main_page = [
        want("Files Fixture", Some("app")),
        want("Split", None),
        want("", Some("untitled")),
        want("Arrange", None),
    ];
    assert_eq!(
        top_items(&s, files::ID, files::MENUBAR),
        main_page,
        "{}",
        app.module()
    );
    let all = menus(&s, files::ID, files::MENUBAR);
    for action in ["app.about", "app.split-menu"] {
        assert!(all.contains(&format!("'action': <'{action}'>")), "{all}");
    }
    for x in ["app.row-main", "app.hidden-page", "More Options"] {
        assert!(!all.contains(x), "{x}: {all}");
    }
    let line = "not exported: menu button Some(\"Row Menu\") (not in a header bar or toolbar)";
    assert!(app.module().contains(line), "{line}:\n{}", app.module());
    nothing_excluded(&s);

    // The hidden page shows: its header bar's menu is exported (content
    // before the toolbar view's top bar), the main page's are not.
    act(&s, &app, "test-page-hidden", "PAGE hidden");
    let session = &s;
    let shows = |label: &'static str, want: bool| {
        move || {
            let has = top_items(session, files::ID, files::MENUBAR)
                .iter()
                .any(|t| t.label == label);
            (has == want).then_some(())
        }
    };
    assert!(
        wait_for(5, shows("Hidden Page Menu", true)).is_some(),
        "{}",
        app.module()
    );
    let labels: Vec<String> = top_items(&s, files::ID, files::MENUBAR)
        .into_iter()
        .map(|t| t.label)
        .collect();
    assert_eq!(
        labels,
        ["Files Fixture", "Hidden Page Menu", "Split", "", "Arrange"]
    );
    // And back.
    act(&s, &app, "test-page-main", "PAGE main");
    assert!(
        wait_for(5, shows("Hidden Page Menu", false)).is_some(),
        "{}",
        app.module()
    );
    assert_eq!(top_items(&s, files::ID, files::MENUBAR), main_page);
    assert!(!menus(&s, files::ID, files::MENUBAR).contains("app.row-main"));
    assert!(app.alive());
    assert!(!app.output().contains("CRITICAL"), "{}", app.output());
    assert!(!app.module().contains("PANIC"), "{}", app.module());
}
