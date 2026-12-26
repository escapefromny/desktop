//! The gjs fixture app (fixture.js) and reading what it and the module
//! export.

use super::{App, Session, support_dir};

pub const ID: &str = "com.escapefromny.Gtk4MenusFixture";
pub const PATH: &str = "/com/escapefromny/Gtk4MenusFixture";
pub const WIN: &str = "/com/escapefromny/Gtk4MenusFixture/window/1";
pub const MENUBAR: &str = "/com/escapefromny/Gtk4MenusFixture/menus/menubar";

/// Launches the fixture and waits for its READY line (600 ms after its
/// first map). GLib criticals are fatal in it: a module bug that trips one
/// kills the app and fails the test.
pub fn launch(s: &Session, name: &str, extra: &[(&str, &str)], with_module: bool) -> App {
    let js = support_dir().join("fixture.js");
    let mut env = vec![("G_DEBUG", "fatal-criticals")];
    env.extend_from_slice(extra);
    let app = s.launch(
        name,
        &["gjs", "-m", js.to_str().unwrap()],
        &env,
        with_module,
    );
    assert!(
        app.wait_output("FIXTURE READY", 30),
        "{name}: fixture not ready:\n{}\nmodule:\n{}",
        app.output(),
        app.module()
    );
    app
}

/// The last widget-tree dump: (SHOW-MENUBAR value, tree lines).
pub fn dump(app: &App) -> (String, Vec<String>) {
    let out = app.output();
    let show = out
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix("FIXTURE SHOW-MENUBAR "))
        .unwrap_or_default()
        .to_string();
    let block = out
        .rsplit_once("FIXTURE DUMP-BEGIN")
        .map(|(_, b)| b)
        .unwrap_or_default();
    let tree = block
        .lines()
        .take_while(|l| !l.starts_with("FIXTURE DUMP-END"))
        .filter_map(|l| l.strip_prefix("FIXTURE TREE "))
        .map(str::to_string)
        .collect();
    (show, tree)
}

pub fn app_action(s: &Session, name: &str) {
    s.call(ID, PATH, "org.gtk.Actions.Activate", &[name, "[]", "{}"])
        .unwrap_or_else(|e| panic!("activate app.{name}: {e}"));
}

pub fn win_action(s: &Session, name: &str, param: &str) -> Result<String, String> {
    s.call(ID, WIN, "org.gtk.Actions.Activate", &[name, param, "{}"])
}

/// `org.gtk.Actions.Describe` of a window action, e.g.
/// `((true, signature '', [<false>]),)`.
pub fn describe(s: &Session, name: &str) -> String {
    s.call(ID, WIN, "org.gtk.Actions.Describe", &[name])
        .unwrap_or_else(|e| panic!("describe {name}: {e}"))
}

/// `org.gtk.Menus.Start` of `path` on `dest`, groups 0..16 (the menubar,
/// its submenus and their sections).
pub fn menus(s: &Session, dest: &str, path: &str) -> String {
    let groups = format!(
        "[{}]",
        (0..16).map(|g| g.to_string()).collect::<Vec<_>>().join(",")
    );
    s.call(dest, path, "org.gtk.Menus.Start", &[&groups])
        .unwrap_or_else(|e| panic!("Menus.Start {path}: {e}"))
}

/// A top-level item of the exported menubar.
#[derive(Debug, PartialEq, Eq)]
pub struct Top {
    pub label: String,
    pub source: Option<String>,
    pub role: Option<String>,
}

fn attr(dict: &str, name: &str) -> Option<String> {
    let rest = dict.split_once(&format!("'{name}': <'"))?.1;
    Some(rest.split_once("'>")?.0.to_string())
}

/// The top-level items as D-Bus gives them (each item's attribute dict, in
/// GVariant text): group 0, menu 0 of `Start([0])`.
pub fn top_dicts(s: &Session, dest: &str, path: &str) -> Vec<String> {
    let out = s
        .call(dest, path, "org.gtk.Menus.Start", &["[0]"])
        .unwrap_or_else(|e| panic!("Menus.Start [0]: {e}"));
    let Some(body) = out.split_once("[{").map(|(_, b)| b) else {
        return Vec::new();
    };
    let body = body.rsplit_once("}]").map_or(body, |(b, _)| b);
    body.split("}, {").map(str::to_string).collect()
}

/// The top-level items (an item without a label: `label` empty).
pub fn top_items(s: &Session, dest: &str, path: &str) -> Vec<Top> {
    top_dicts(s, dest, path)
        .iter()
        .map(|d| Top {
            label: attr(d, "label").unwrap_or_default(),
            source: attr(d, "x-efny-source"),
            role: attr(d, "x-efny-role"),
        })
        .collect()
}

/// The marker every top-level item must carry.
pub fn mark() -> String {
    format!("gtk4-menus {}", env!("CARGO_PKG_VERSION"))
}

/// How many lines of the app's output are exactly `FIXTURE <line>`.
pub fn count(app: &App, line: &str) -> usize {
    let want = format!("FIXTURE {line}");
    app.output().lines().filter(|l| *l == want).count()
}

/// Runs the app action `action` (one that dumps the widget tree) and
/// returns that new dump.
pub fn fresh_dump(s: &Session, app: &App, action: &str) -> (String, Vec<String>) {
    let before = count(app, "DUMP-END");
    app_action(s, action);
    assert!(
        super::wait_for(10, || (count(app, "DUMP-END") > before).then_some(())).is_some(),
        "no dump after {action}:\n{}",
        app.output()
    );
    dump(app)
}

/// The labels of the exported menubar's top-level items.
pub fn top_labels(s: &Session) -> Vec<String> {
    top_items(s, ID, MENUBAR)
        .into_iter()
        .map(|t| t.label)
        .collect()
}
