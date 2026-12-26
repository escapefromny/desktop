//! Nested-shell integration tests: activation through the exported
//! actions reaches the fixture, proxies mirror state (P2-4), refills on
//! items-changed and on a model set later (the panic knob is in
//! fixture_panic.rs). No window-state action is ever activated (rule R1;
//! the fixture has none in its menus).
//!
//! Ignored by default (nested headless gnome-shell, gjs, dbus-daemon,
//! gdbus). Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test fixture_actions -- --ignored --test-threads=1

mod support;

use support::Session;
use support::fixture::{self, app_action, describe, win_action};

const STATELESS: &str = "((true, signature '', @av []),)";

fn state(on: bool) -> String {
    format!("((true, signature '', [<{on}>]),)")
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn activation_reaches_the_app_and_proxies_follow_its_state() {
    let s = Session::up("actions");
    let app = fixture::launch(&s, "actions", &[], true);
    let expect = |line: &str| {
        assert!(
            app.wait_output(line, 5),
            "missing {line:?}:\n{}",
            app.output()
        )
    };

    // Direct app action, a class action, an action of a group inserted on
    // a menu button: all reach the app.
    app_action(&s, "about");
    expect("FIXTURE ACTIVATED app.about");
    win_action(&s, "efny.fixture.hello", "[]").unwrap();
    expect("FIXTURE ACTIVATED fixture.hello");
    win_action(&s, "efny.edit.copy", "[]").unwrap();
    expect("FIXTURE ACTIVATED edit.copy");
    // A real win.* radio, exported as it is, with its target.
    win_action(&s, "mode", "[<'advanced'>]").unwrap();
    expect("FIXTURE STATE mode 'advanced'");

    // A property action: stateful from the start, follows the property.
    assert_eq!(describe(&s, "efny.fixture.compact").trim(), state(false));
    win_action(&s, "efny.fixture.compact", "[]").unwrap();
    expect("FIXTURE STATE compact true");
    assert_eq!(describe(&s, "efny.fixture.compact").trim(), state(true));

    // A check item of an inserted group whose popover GTK has built: the
    // proxy mirrors the menu item, both ways (mnemonic label `_Case
    // Sensitive` matched to the item's text).
    assert_eq!(
        describe(&s, "efny.search-options.case-sensitive").trim(),
        state(false)
    );
    win_action(&s, "efny.search-options.case-sensitive", "[]").unwrap();
    expect("FIXTURE STATE case-sensitive true");
    assert!(
        support::wait_for(3, || (describe(&s, "efny.search-options.case-sensitive")
            .trim()
            == state(true))
        .then_some(()))
        .is_some()
    );
    s.call(
        fixture::ID,
        fixture::WIN,
        "org.gtk.Actions.SetState",
        &["efny.search-options.case-sensitive", "<false>", "{}"],
    )
    .unwrap();
    expect("FIXTURE STATE case-sensitive false");
    assert!(
        support::wait_for(3, || (describe(&s, "efny.search-options.case-sensitive")
            .trim()
            == state(false))
        .then_some(()))
        .is_some()
    );
    // Popping the app's popover up and down changes nothing about that.
    app_action(&s, "test-popup");
    assert!(
        app.wait_module("refresh scheduled (popover map)", 5),
        "{}",
        app.module()
    );
    app_action(&s, "test-popdown");

    // Two items labelled Wrap for two actions: the module cannot tell
    // which menu item is whose, so the proxy is stateless (P2-4) ...
    assert_eq!(describe(&s, "efny.search-options.wrap").trim(), STATELESS);
    // ... until the app's menu changes so that it can: then the proxy is
    // replaced by a stateful one, and the menubar is refilled.
    app_action(&s, "test-mutate");
    expect("FIXTURE MUTATED");
    assert!(
        app.wait_module("efny.search-options.wrap: now stateful", 5),
        "{}",
        app.module()
    );
    assert_eq!(
        describe(&s, "efny.search-options.wrap").trim(),
        state(false)
    );
    win_action(&s, "efny.search-options.wrap", "[]").unwrap();
    expect("FIXTURE STATE wrap true");
    assert!(
        support::wait_for(3, || (describe(&s, "efny.search-options.wrap").trim()
            == state(true))
        .then_some(()))
        .is_some()
    );
    let menus = fixture::menus(&s, fixture::ID, fixture::MENUBAR);
    assert!(
        menus.contains("'label': <'By Size'>"),
        "refilled on items-changed: {menus}"
    );
    assert!(!menus.contains("app.wrap-legacy"), "{menus}");

    // A button that gets its model only at its first popup: picked up.
    assert!(
        !fixture::top_items(&s, fixture::ID, fixture::MENUBAR)
            .iter()
            .any(|t| t.label == "Lazy")
    );
    app_action(&s, "test-popup-lazy");
    expect("FIXTURE LAZY-MODEL-SET");
    assert!(
        support::wait_for(5, || fixture::top_items(&s, fixture::ID, fixture::MENUBAR)
            .iter()
            .any(|t| t.label == "Lazy")
            .then_some(()))
        .is_some()
    );

    assert!(app.alive());
    assert!(!app.output().contains("CRITICAL"), "{}", app.output());
    assert!(!app.module().contains("PANIC"), "{}", app.module());
}
