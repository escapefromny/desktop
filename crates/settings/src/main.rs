//! `efny-settings`: EscapeFromNY desktop settings application.

use std::io::Write;

use efny_settings::cli::{self, Action};

fn main() {
    efnyui::theme::answer();
    match cli::parse(std::env::args().skip(1)) {
        Action::Print(text) => {
            let _ = writeln!(std::io::stdout(), "{text}");
        }
        Action::Run => {
            let store = efny_settings::gsettings::Store::discover();
            let tray_path = efny_settings::tray_config::default_path();
            if let Err(err) = efny_settings::ui::run(store, tray_path) {
                let _ = writeln!(std::io::stderr(), "efny-settings: {err:#}");
                std::process::exit(1);
            }
        }
    }
}
