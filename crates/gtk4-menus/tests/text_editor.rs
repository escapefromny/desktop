//! Nested-shell integration test with a real GTK 4 / libadwaita app,
//! GNOME Text Editor: Mutter gets the menubar path, the menubar is the
//! primary menu alone, with the marker and the app role (F1: the search
//! bar's options menu is search UI and the text view's context menu is not
//! a menu button's, so neither is exported), and a harmless proxied action
//! (Find/Replace, which reveals the search bar) reaches the app. Never a
//! window-state action (rule R1: the menu has Fullscreen; it is not
//! touched).
//!
//! Ignored by default (nested headless gnome-shell, gnome-text-editor,
//! dbus-daemon, gdbus). Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test text_editor -- --ignored --test-threads=1

mod support;

use support::fixture::{Top, mark, menus, top_items};
use support::{App, Session};

const ID: &str = "org.gnome.TextEditor";
const MENUBAR: &str = "/org/gnome/TextEditor/menus/menubar";
const WIN: &str = "/org/gnome/TextEditor/window/1";

fn launch(s: &Session, name: &str, with_module: bool) -> App {
    let app = s.launch(
        name,
        &["gnome-text-editor", "--ignore-session"],
        &[],
        with_module,
    );
    s.window_of(app.pid);
    app
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn text_editor_exports_its_menus() {
    let s = Session::up("te");
    let control = launch(&s, "control", false);
    let control_win = s.window_of(control.pid);
    assert_eq!(control_win.menubar, "");
    control.close();

    let app = launch(&s, "module", true);
    assert!(app.wait_module("refresh: ", 10), "{}", app.module());
    let win = s.window_of(app.pid);
    assert_eq!(win.menubar, MENUBAR, "Mutter got the menubar path");
    assert_eq!(
        win.size, control_win.size,
        "same window size as without the module"
    );

    let top = top_items(&s, ID, MENUBAR);
    // The hamburger (open-menu-symbolic; Text Editor does not set
    // `primary`), named from the .desktop file, and nothing else.
    assert_eq!(
        top,
        [Top {
            label: "Text Editor".into(),
            source: Some(mark()),
            role: Some("app".into())
        }],
        "{}",
        app.module()
    );
    let all = menus(&s, ID, MENUBAR);
    assert!(!all.contains("search-options"), "{all}");
    assert!(!all.contains("Context Menu"), "{all}");
    assert!(
        all.contains("'action': <'win.efny.page.begin-search'>"),
        "{all}"
    );
    let actions = s.call(ID, WIN, "org.gtk.Actions.List", &[]).unwrap();
    assert!(!actions.contains("efny.search-options."), "{actions}");

    // A proxy of the primary menu (a group inserted on the page) reaches
    // the app.
    s.call(
        ID,
        WIN,
        "org.gtk.Actions.Activate",
        &["efny.page.begin-search", "[]", "{}"],
    )
    .unwrap();
    assert!(
        app.wait_module("proxy activate page.begin-search -> activated", 5),
        "{}",
        app.module()
    );
    assert!(app.alive());
    assert!(!app.module().contains("PANIC"));
}
