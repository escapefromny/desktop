//! Nested-shell integration tests: gnome-shell inert with the module, the
//! fixture's export (Mutter's path, marker, labels, dedupe, UI unchanged),
//! the kill switch, and windows that exist when the module loads.
//!
//! Ignored by default: they need gnome-shell, gjs, dbus-daemon and gdbus,
//! and start a nested headless shell with private buses. Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test fixture_export -- --ignored --test-threads=1

mod support;

use support::fixture::{self, Top};
use support::{Session, read};

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn gnome_shell_with_the_module_is_inert() {
    let s = Session::up("shell");
    let log = support::wait_for(10, || {
        let l = read(&s.shell_module_log);
        l.contains("(exe /usr/bin/gnome-shell)").then_some(l)
    })
    .expect("the shell loaded the module (GIO_EXTRA_MODULES) and logged its gate");
    let shell: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("(exe /usr/bin/gnome-shell)"))
        .collect();
    assert_eq!(shell.len(), 1, "one line for the shell: {log}");
    assert!(
        shell[0].contains(r#"inert: Denied { rule: "gnome-shell", name: "gnome-shell" }"#),
        "{log}"
    );
    let pid = shell[0]
        .split(" pid=")
        .nth(1)
        .and_then(|r| r.split(' ').next())
        .expect("pid");
    // Nothing else, for the shell or anything it spawned: every line is a
    // gate decision.
    for l in log.lines() {
        assert!(l.contains(" inert: "), "a line that is not a denial: {l}");
    }
    // No resident pin: GIO unloaded the module from the shell again, so
    // none of its code (hooks included) is mapped there.
    let maps = read(std::path::Path::new(&format!("/proc/{pid}/maps")));
    assert!(!maps.is_empty(), "shell {pid} maps readable");
    assert!(
        !maps.contains("libefnygtk4menus"),
        "module still mapped in gnome-shell"
    );
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn fixture_menus_are_exported_marked_labelled_and_the_ui_unchanged() {
    let s = Session::up("export");
    let control = fixture::launch(&s, "control", &[("FIXTURE_DUMP", "1")], false);
    let control_win = s.window_of(control.pid);
    assert_eq!(control_win.menubar, "", "no menubar without the module");
    let (control_show, control_tree) = fixture::dump(&control);
    control.close();

    let app = fixture::launch(&s, "module", &[("FIXTURE_DUMP", "1")], true);
    let win = s.window_of(app.pid);
    assert_eq!(
        win.menubar,
        fixture::MENUBAR,
        "Mutter got the menubar path at realize"
    );
    assert_eq!(win.size, control_win.size);
    let (show, tree) = fixture::dump(&app);
    // GTK 4's default is FALSE already; the module keeps it FALSE.
    assert_eq!(
        (control_show.as_str(), show.as_str()),
        ("false", "false"),
        "show-menubar FALSE"
    );
    assert!(tree.len() > 50, "a real tree: {}", tree.len());
    assert_eq!(
        tree, control_tree,
        "widget tree (types, visibility, mapping, sizes) unchanged"
    );
    assert!(
        !tree.iter().any(|l| l.contains("GtkPopoverMenuBar")),
        "no in-window menubar"
    );

    let mark = Some(fixture::mark());
    let top = fixture::top_items(&s, fixture::ID, fixture::MENUBAR);
    let want = |label: &str, role: Option<&str>| Top {
        label: label.into(),
        source: mark.clone(),
        role: role.map(Into::into),
    };
    // The primary menu first, by the app's name (no .desktop: the name it
    // set); the duplicates (same model, identical copy) and the empty
    // button dropped; the icon-only button (no label, no tooltip) untitled,
    // never labelled from its icon (F1, RA2-2); then
    // header bar order. The label's context menu is not a menu button's:
    // never exported (F1).
    assert_eq!(
        top,
        [
            want("Menus Fixture", Some("app")),
            want("View Options", None),
            want("", Some("untitled")),
            want("Edit", None)
        ]
    );
    let all = fixture::menus(&s, fixture::ID, fixture::MENUBAR);
    for action in [
        "app.about",
        "app.preferences",
        "win.mode",
        "win.efny.fixture.hello",
        "win.efny.fixture.compact",
        "win.efny.search-options.case-sensitive",
        "win.efny.edit.copy",
    ] {
        assert!(
            all.contains(&format!("'action': <'{action}'>")),
            "{action} in {all}"
        );
    }
    let no_context = |why: &str| {
        let all = fixture::menus(&s, fixture::ID, fixture::MENUBAR);
        assert!(!all.contains("context.copy"), "{why}: {all}");
        assert!(!all.contains("Context Menu"), "{why}: {all}");
        let actions = s
            .call(fixture::ID, fixture::WIN, "org.gtk.Actions.List", &[])
            .unwrap();
        assert!(!actions.contains("efny.context."), "{why}: {actions}");
    };
    no_context("at the first fill");
    // The context menu maps; a refill follows (a model change): still not.
    fixture::app_action(&s, "test-popup-context");
    assert!(
        app.wait_output("FIXTURE POPUP context", 5),
        "{}",
        app.output()
    );
    fixture::app_action(&s, "test-mutate");
    let refilled = || {
        fixture::menus(&s, fixture::ID, fixture::MENUBAR)
            .contains("'label': <'By Size'>")
            .then_some(())
    };
    assert!(support::wait_for(5, refilled).is_some(), "{}", app.module());
    no_context("after its popover mapped and a refill");
    assert_eq!(fixture::top_items(&s, fixture::ID, fixture::MENUBAR), top);
    assert!(app.alive());
    assert!(!app.output().contains("CRITICAL"), "{}", app.output());
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn the_kill_switch_env_and_file_leave_the_app_untouched() {
    let s = Session::up("kill");
    let control = fixture::launch(&s, "control", &[("FIXTURE_DUMP", "1")], false);
    let (control_show, control_tree) = fixture::dump(&control);
    control.close();

    let check = |app: &support::App, decision: &str| {
        let win = s.window_of(app.pid);
        assert_eq!(win.menubar, "", "no menubar");
        let (show, tree) = fixture::dump(app);
        assert_eq!(show, control_show, "show-menubar untouched");
        assert_eq!(tree, control_tree);
        let log = app.module();
        assert_eq!(
            log.lines().count(),
            1,
            "the gate's line and nothing else: {log}"
        );
        assert!(log.contains(&format!("inert: {decision}")), "{log}");
        assert!(
            s.call(
                fixture::ID,
                fixture::MENUBAR,
                "org.gtk.Menus.Start",
                &["[0]"]
            )
            .map_or(true, |o| !o.contains("x-efny-source"))
        );
    };
    let env = fixture::launch(
        &s,
        "env",
        &[("FIXTURE_DUMP", "1"), ("EFNY_GTK4_MENUS", "0")],
        true,
    );
    check(&env, "KillSwitchEnv");
    env.close();

    let file = s.dir.join("cfg/escapefromny/gtk4-menus.disabled");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"").unwrap();
    let by_file = fixture::launch(&s, "file", &[("FIXTURE_DUMP", "1")], true);
    check(&by_file, &format!("KillSwitchFile({:?})", file));
    by_file.close();
    std::fs::remove_file(&file).unwrap();

    // Without the switch the same launch exports (the switch was the cause).
    let on = fixture::launch(&s, "on", &[], true);
    assert_eq!(s.window_of(on.pid).menubar, fixture::MENUBAR);
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn windows_that_exist_when_the_module_loads() {
    let s = Session::up("late");
    let dir = s.module_dir.to_str().unwrap().to_string();
    // Loaded after the window was added to the app, before it realized:
    // taken at load and exported.
    let before = fixture::launch(&s, "before", &[("FIXTURE_LATE_LOAD", &dir)], false);
    assert!(
        before.output().contains("FIXTURE LATE-LOAD before-realize"),
        "{}",
        before.output()
    );
    assert!(
        before
            .module()
            .contains("existing at load: Gjs_FixtureWindow"),
        "{}",
        before.module()
    );
    assert_eq!(s.window_of(before.pid).menubar, fixture::MENUBAR);
    assert_eq!(
        fixture::top_items(&s, fixture::ID, fixture::MENUBAR)[0].label,
        "Menus Fixture"
    );
    before.close();

    // Loaded after the window mapped: too late for Mutter; the module
    // hides the in-window menubar it would cause and exports nothing for it.
    let after = fixture::launch(
        &s,
        "after",
        &[
            ("FIXTURE_LATE_LOAD", &dir),
            ("FIXTURE_LATE_WHEN", "after-map"),
            ("FIXTURE_DUMP", "1"),
        ],
        false,
    );
    assert!(
        after
            .module()
            .contains("already realized: cannot export for this window"),
        "{}",
        after.module()
    );
    assert_eq!(s.window_of(after.pid).menubar, "");
    let (show, tree) = fixture::dump(&after);
    assert_eq!(show, "false");
    assert!(
        !tree.iter().any(|l| l.contains("GtkPopoverMenuBar")),
        "no in-window menubar appeared"
    );
    assert!(after.alive());
    after.close();

    // Loaded from a worker thread (PyGObject): the existing window is
    // looked at from the main loop, never from that thread. By then it has
    // realized, so it is left alone; the app runs on.
    let py = support::support_dir().join("late_thread.py");
    let thread = s.launch(
        "thread",
        &["python3", "-I", py.to_str().unwrap()],
        &[("LATE_LOAD", &dir), ("G_DEBUG", "fatal-criticals")],
        false,
    );
    assert!(thread.wait_output("READY", 30), "{}", thread.output());
    assert!(thread.output().contains("LATE-LOADED-ON-WORKER"));
    let log = thread.module();
    assert!(
        log.contains("loaded off the main thread: existing windows from the main loop"),
        "{log}"
    );
    assert!(
        thread.wait_module("existing at load: GtkApplicationWindow", 5),
        "{}",
        thread.module()
    );
    assert!(thread.alive());
}
