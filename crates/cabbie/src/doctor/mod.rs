//! `cabbie doctor`: checks the installation against keys.md, Permissions
//! and install, and reports each check as pass, warn or fail with a reason
//! and a fix. It never changes anything.

mod checks;
#[cfg(test)]
mod fake;
mod parse;
mod real;
mod report;
mod system;

use std::io::Write;
use std::path::PathBuf;

use cabbie_config::settings::OptionChars;

pub use real::Real;

use checks::ibus::OptionCharsSource;
use report::{Finding, Status};
use system::System;

/// The name of the uinput keyboard `cabbie serve` creates, which the
/// libinput quirk matches. In test mode it is named `cabbie-test*` instead
/// (keys.md, Test plan).
pub use cabbie_devices::OUTPUT_KEYBOARD;

/// The EscapeFromNY GNOME Shell extension's UUID (the extension repo's
/// `metadata.json`).
pub const EXTENSION_UUID: &str = "snake@escapefromny";

/// The systemd user unit.
pub const UNIT: &str = "cabbie.service";

/// Where the installer puts the binary; the unit's `ExecStart`.
pub const BINARY: &str = "/usr/local/bin/cabbie";

/// The fix for anything the installer puts in place: the repository's
/// installer with the keys part (install/README.md).
pub const INSTALL: &str = "`sh install/install.sh install --with-keys`";

/// Every check, in the order of keys.md, Permissions and install.
pub fn findings(
    sys: &dyn System,
    interactive: bool,
    option_chars: &OptionCharsSource,
) -> Vec<Finding> {
    vec![
        checks::shipped::check(sys),
        checks::udev::check(sys),
        checks::modules::check(sys),
        checks::hid_apple::check(sys),
        checks::quirk::check(sys),
        checks::unit::check(sys),
        checks::desktop::check(sys),
        checks::gnome::overlay_key(sys),
        checks::gnome::toggle_overview(sys),
        checks::accounts::check(sys),
        checks::xkb::check(sys),
        checks::toshy::check(sys),
        checks::gnome::extension(sys),
        checks::ibus::check(sys, interactive, option_chars),
        checks::firefox::check(sys),
    ]
}

/// The `option_chars` setting of the config in `roots`, or the default
/// (`us`) with a note when the config does not load.
pub fn option_chars(roots: &[PathBuf]) -> OptionCharsSource {
    match cabbie_config::load(roots) {
        Ok(config) => OptionCharsSource {
            value: config.settings().option_chars,
            note: None,
        },
        Err(errors) => OptionCharsSource {
            value: OptionChars::Us,
            note: Some(match errors.iter().next() {
                Some(first) => format!("the config has errors, first {first}"),
                None => "the config has errors".to_owned(),
            }),
        },
    }
}

/// Runs every check, prints the report to `out` and returns the exit
/// status: 0, or [`crate::EXIT_FAILURE`] if any check failed.
pub fn run(sys: &dyn System, interactive: bool, roots: &[PathBuf], out: &mut impl Write) -> u8 {
    let findings = findings(sys, interactive, &option_chars(roots));
    report::render(&findings, out);
    if findings.iter().any(|f| f.status == Status::Fail) {
        crate::EXIT_FAILURE
    } else {
        0
    }
}

#[cfg(test)]
mod install_paths_tests;
#[cfg(test)]
mod tests;
