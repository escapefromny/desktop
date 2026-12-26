use super::support::write_app;
use crate::harvest::dump::{parse_args, run, DumpArgs};
use crate::harvest::HarvestEnv;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn argument_parsing() {
    assert_eq!(parse_args(&args(&["org.x.Y"])), Ok(DumpArgs { query: "org.x.Y".into(), json: false, no_cache: false, atspi: None }));
    assert_eq!(parse_args(&args(&["--json", "a.desktop", "--no-cache"])), Ok(DumpArgs { query: "a.desktop".into(), json: true, no_cache: true, atspi: None }));
    assert!(parse_args(&args(&[])).is_err());
    assert!(parse_args(&args(&["--json"])).is_err());
    assert!(parse_args(&args(&["a", "b"])).is_err());
    assert!(parse_args(&args(&["a", "--bogus"])).is_err());
    // --atspi takes the next argument as its file, wherever it sits.
    assert_eq!(parse_args(&args(&["--atspi", "list.txt", "a"])), Ok(DumpArgs { query: "a".into(), json: false, no_cache: false, atspi: Some("list.txt".into()) }));
    assert!(parse_args(&args(&["a", "--atspi"])).is_err());
}

#[test]
fn atspi_list_needs_the_frame_view() {
    let dir = tempfile::tempdir().unwrap();
    write_app(dir.path());
    let (code, out, err) = dump(&env(dir.path()), &["com.example.App", "--atspi", "list.txt"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("--atspi needs --frame"), "{err}");
}

fn dump(env: &HarvestEnv, a: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args(a), env.clone(), &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn env(root: &std::path::Path) -> HarvestEnv {
    HarvestEnv {
        data_dirs: vec![root.join("share")],
        path_dirs: vec![root.join("bin")],
        lib_dirs: vec![],
        cache_dir: Some(root.join("cache")),
    }
}

#[test]
fn readable_tree() {
    let dir = tempfile::tempdir().unwrap();
    write_app(dir.path());
    let (code, out, err) = dump(&env(dir.path()), &["com.example.App"]);
    assert_eq!((code, err.as_str()), (0, ""));
    for want in [
        "App: com.example.App (Example)",
        "build-id abcdef01",
        "UI documents: 3",
        "Menus: 3",
        "menu \"primary_menu\"  (",
        "[.gresource.app] /com/example/App/ui/window.ui)",
        "    custom \"zoom\"",
        "    item \"_New Window\" -> app.new-window\n",
        "    item \"_Open…\" -> win.open  [<Primary>o by title]",
        "  section \"Rotate\"  display-hint=inline-buttons",
        "    item \"Fullscreen\" -> win.fullscreen  [F11 by title]  hidden-when=action-disabled",
        "    submenu \"_Sort By\"",
        "        item \"_Size\" -> win.sort('size' as s)",
        "        item \"_Name\" -> win.sort(name)",
        "    item \"_Keyboard Shortcuts\" -> app.shortcuts  [in shortcuts, accel at runtime]",
        "menu \"image_menu\"  (",
        "[inline@0x",
        "Shortcuts: 10 (8 with accelerator, 2 with action name)",
        "  General / Open  <ctrl>o",
        "  General / Show Shortcuts  app.shortcuts",
    ] {
        assert!(out.contains(want), "missing {want:?} in:\n{out}");
    }
    assert!(!out.contains("[from cache]"));
    let (_, again, _) = dump(&env(dir.path()), &["com.example.App"]);
    assert!(again.contains("[from cache]"));
    let (_, fresh, _) = dump(&env(dir.path()), &["com.example.App", "--no-cache"]);
    assert!(!fresh.contains("[from cache]"));
}

#[test]
fn json_output() {
    let dir = tempfile::tempdir().unwrap();
    let desktop = write_app(dir.path());
    let (code, out, _) = dump(&env(dir.path()), &[desktop.to_str().unwrap(), "--json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["app_id"], "com.example.App");
    assert_eq!(v["name"], "Example");
    assert_eq!(v["cached"], false);
    assert_eq!(v["identity"]["build_id"], "abcdef01");
    assert_eq!(v["menus"][0]["id"], "primary_menu");
    assert_eq!(v["menus"][0]["provenance"]["origin"]["kind"], "elf-section");
    assert_eq!(v["menus"][0]["entries"][0]["type"], "section");
    let item = &v["menus"][0]["entries"][1]["entries"][0];
    assert_eq!(item["type"], "item");
    assert_eq!(item["label"]["text"], "_New Window");
    assert_eq!(item["label"]["translatable"], true);
    // Its attribute and the dialog's "New Window" disagree: no key.
    assert_eq!(item["accel"], serde_json::Value::Null);
    assert_eq!(v["menus"][0]["entries"][1]["entries"][1]["accel_from"], "shortcut-title");
    assert_eq!(v["menus"][2]["provenance"]["origin"]["kind"], "inline");
    assert_eq!(v["shortcuts"].as_array().unwrap().len(), 10);
}

#[test]
fn errors_and_usage() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, err) = dump(&env(dir.path()), &["com.example.Nothing"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("no desktop file found"), "{err}");
    let (code, _, err) = dump(&env(dir.path()), &[]);
    assert_eq!(code, 2);
    assert!(err.contains("usage: snake dump"));
}

/// H1-13: shortcut titles, groups and accelerators (and every other text
/// from an app's files) are escaped like labels, so control characters
/// from a `.ui` file never reach the terminal.
#[test]
fn shortcut_and_other_app_text_is_escaped() {
    use crate::harvest::dump::render;
    use crate::harvest::{desktop::DesktopEntry, AppDraft, AppHarvest, BinaryIdentity, Label, Provenance, ResourceOrigin, ShortcutDraft};
    let prov = Provenance { file: "/bin/x".into(), origin: ResourceOrigin::Inline { offset: 0 } };
    let shortcut = ShortcutDraft {
        title: Label { text: "Clear\u{1b}[2J".into(), translatable: false, context: None },
        group: Some("Gr\noup".into()),
        accelerator: Some("<ctrl>\u{7}q".into()),
        action_name: None,
        provenance: prov,
    };
    let draft = AppDraft {
        identity: BinaryIdentity { path: "/bin/x".into(), mtime_secs: 0, mtime_nanos: 0, size: 1, build_id: None },
        dependencies: vec![],
        menus: vec![],
        shortcuts: vec![shortcut],
        bindings: vec![],
        toolkit: Default::default(),
        sources: vec![],
        warnings: vec!["bad\r entry".into()],
    };
    let h = AppHarvest { desktop: DesktopEntry { id: "x".into(), name: Some("N\u{1b}".into()), ..Default::default() }, draft, cached: false };
    let out = render(&h);
    assert!(!out.chars().any(|c| c.is_control() && c != '\n'), "{out:?}");
    assert!(out.contains("  Gr\\noup / Clear\\u{1b}[2J  <ctrl>\\u{7}q"), "{out}");
    assert!(out.contains("  bad\\r entry"), "{out}");
    assert!(out.contains("App: x (N\\u{1b})"), "{out}");
    let bidi = AppHarvest { desktop: DesktopEntry { name: Some("a\u{202e}b'c".into()), ..h.desktop.clone() }, ..h };
    assert!(render(&bidi).contains("(a\\u{202e}b'c)"), "quotes stay as they are");
}

/// H1-17: the desktop file and binary paths are app-derived too (a file
/// name, an absolute `Exec`/`TryExec`), so they are escaped as well.
#[test]
fn desktop_and_binary_paths_are_escaped() {
    use crate::harvest::dump::render;
    use crate::harvest::{desktop::DesktopEntry, AppDraft, AppHarvest, BinaryIdentity};
    let path = "/opt/x\u{1b}]0;title\u{7}/bin\r\u{202e}y";
    let draft = AppDraft {
        identity: BinaryIdentity { path: path.into(), mtime_secs: 0, mtime_nanos: 0, size: 1, build_id: None },
        dependencies: vec![],
        menus: vec![],
        shortcuts: vec![],
        bindings: vec![],
        toolkit: Default::default(),
        sources: vec![],
        warnings: vec![],
    };
    let desktop = DesktopEntry { id: "x".into(), path: "/apps/x\u{1b}[2J.desktop".into(), ..Default::default() };
    let out = render(&AppHarvest { desktop, draft, cached: false });
    assert!(!out.chars().any(|c| (c.is_control() && c != '\n') || c == '\u{202e}'), "{out:?}");
    assert!(out.contains("Desktop file: /apps/x\\u{1b}[2J.desktop\n"), "{out}");
    assert!(out.contains("Binary: /opt/x\\u{1b}]0;title\\u{7}/bin\\r\\u{202e}y (1 bytes)"), "{out}");
}
