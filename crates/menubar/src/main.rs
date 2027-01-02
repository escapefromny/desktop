//! `efny-menubar`: the menu bar. GNOME Shell's extension runs it with
//! `--hosted`, in its panel's place. Without that it is a plain window, and
//! with `--demo` it shows a made-up app with one of every kind of item.
use std::io::Write;

use efny_menubar::ui::{self, Mode};

fn main() {
    efnyui::theme::answer();
    if std::env::args().nth(1).is_some_and(|a| a == "--version") {
        // What the installer holds the build to.
        let _ = writeln!(std::io::stdout(), "efny-menubar {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    efnyui::thrift::start(|m| efny_menubar::log::line(m));
    let given = |flag| std::env::args().any(|a| a == flag);
    let mode = if given("--hosted") { Mode::Hosted } else if given("--demo") { Mode::Demo } else { Mode::Window };
    if let Err(e) = ui::run(mode) {
        efny_menubar::log::line(format_args!("cannot start: {e}"));
        std::process::exit(1);
    }
}
