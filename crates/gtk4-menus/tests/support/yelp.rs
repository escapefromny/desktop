//! The Yelp-shaped gjs/libadwaita fixture app (yelp_fixture.js).

use super::{App, Session, support_dir};

pub const ID: &str = "com.escapefromny.Gtk4MenusYelp";
pub const PATH: &str = "/com/escapefromny/Gtk4MenusYelp";
pub const WIN: &str = "/com/escapefromny/Gtk4MenusYelp/window/1";
pub const MENUBAR: &str = "/com/escapefromny/Gtk4MenusYelp/menus/menubar";

/// Launches the fixture and waits for its READY line (600 ms after its
/// first map). GLib criticals are fatal in it.
pub fn launch(s: &Session, name: &str, extra: &[(&str, &str)]) -> App {
    let js = support_dir().join("yelp_fixture.js");
    let mut env = vec![("G_DEBUG", "fatal-criticals")];
    env.extend_from_slice(extra);
    let app = s.launch(name, &["gjs", "-m", js.to_str().unwrap()], &env, true);
    assert!(
        app.wait_output("YELP READY", 30),
        "{name}: yelp fixture not ready:\n{}\nmodule:\n{}",
        app.output(),
        app.module()
    );
    app
}

/// Runs the app action `name` and waits for the fixture's `YELP <line>`.
pub fn act(s: &Session, app: &App, name: &str, line: &str) {
    s.call(ID, PATH, "org.gtk.Actions.Activate", &[name, "[]", "{}"])
        .unwrap_or_else(|e| panic!("activate app.{name}: {e}"));
    assert!(
        app.wait_output(&format!("YELP {line}"), 5),
        "no {line:?} after app.{name}:\n{}",
        app.output()
    );
}
