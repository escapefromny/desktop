//! What the GTK 4 menus tests (gtk4_menus.rs, gtk4_remove.rs, gtk4_env.rs)
//! share: the installer's lines for the option and views of the staged
//! files.

use std::collections::BTreeMap;

use super::{GTK4_SO, Scratch, tree_files};

pub const LEFT_OUT: &str =
    "# GTK 4 menus: not installed, and left out (--with-gtk4-menus adds them)\n";
pub const INSTALL: &str = "# GTK 4 menus: install (--with-gtk4-menus)\n";
pub const UPGRADED: &str =
    "# GTK 4 menus: installed, so upgraded (--without-gtk4-menus removes them)\n";
pub const REMOVE: &str = "# GTK 4 menus: remove the earlier install (--without-gtk4-menus)\n";
/// Turned off by hand: the module without the env file as written.
pub const OFF_NO_ENV: &str = "# GTK 4 menus: installed, but turned off (no environment file); left as it is, and --with-gtk4-menus turns it back on\n";
pub const OFF_CHANGED_ENV: &str = "# GTK 4 menus: installed, but turned off (environment file changed, kept as it is); left as it is, and --with-gtk4-menus turns it back on\n";
/// The closing note after an install, and after a removal.
pub const TAKES_EFFECT: &str = "The GTK 4 menus take effect once all your sessions have ended (or after a reboot); with linger, after a reboot: ";
pub const GONE: &str = "The GTK 4 menus module is gone; apps already running keep it until they quit, and the session drops GIO_EXTRA_MODULES once all your sessions have ended (or after a reboot); with linger, after a reboot.\n";

/// The two ways to remove the option.
pub const REMOVALS: [&[&str]; 2] = [&["uninstall"], &["install", "--without-gtk4-menus"]];

/// Whether the module and the env file are staged.
pub fn staged(s: &Scratch) -> [bool; 2] {
    [s.staged(GTK4_SO).exists(), s.staged_gtk4_env().exists()]
}

/// The last cargo build the run made.
pub fn last_cargo(s: &Scratch) -> String {
    let builds = s.builds();
    let line = builds.lines().rfind(|l| l.starts_with("cargo build"));
    line.expect("a cargo build").to_owned()
}

/// Every staged file, as a map from path to text.
pub fn tree(s: &Scratch) -> BTreeMap<String, String> {
    tree_files(&s.dest()).into_iter().collect()
}
