//! The four supported products: their core binaries and their log files.
//!
//! Every name and path here comes from the products' own source; see
//! `LOGS.md` in this crate for the source of each entry.

use std::fmt;
use std::path::{Path, PathBuf};

/// A keyboard-sharing product the watcher knows about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Product {
    Deskflow,
    Synergy,
    InputLeap,
    Barrier,
}

impl Product {
    /// Every supported product, in a fixed order.
    pub const ALL: [Product; 4] = [
        Product::Deskflow,
        Product::Synergy,
        Product::InputLeap,
        Product::Barrier,
    ];

    /// The product's display name.
    pub fn name(self) -> &'static str {
        match self {
            Product::Deskflow => "Deskflow",
            Product::Synergy => "Synergy",
            Product::InputLeap => "Input Leap",
            Product::Barrier => "Barrier",
        }
    }

    /// The product's default log files, in preference order for ties.
    /// Relative paths are relative to the user's home directory.
    fn log_paths(self) -> &'static [&'static str] {
        match self {
            Product::Deskflow => &["deskflow.log", ".local/state/Deskflow/deskflow.log"],
            Product::Synergy => &[
                ".config/Synergy/synergy.log",
                "synergy.log",
                "synergy-stream.log",
                "/var/log/synergy.log",
            ],
            Product::InputLeap => &["/var/log/input-leap.log"],
            Product::Barrier => &["/var/log/barrier.log"],
        }
    }

    /// The product's default log files. Relative paths resolve against
    /// `home`, absolute ones against `root` (`/` outside tests).
    pub fn default_logs(self, home: &Path, root: &Path) -> Vec<PathBuf> {
        self.log_paths()
            .iter()
            .map(|p| match p.strip_prefix('/') {
                Some(abs) => root.join(abs),
                None => home.join(p),
            })
            .collect()
    }
}

impl fmt::Display for Product {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Which side of the sharing session a process is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// This machine's keyboard is shared with other machines.
    Server,
    /// This machine receives another machine's keyboard.
    Client,
}

/// How a core binary tells its role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BinaryKind {
    /// The binary's name fixes the role (`barriers`, `barrierc`, ...).
    Fixed(Role),
    /// A single binary told apart by a `server` or `client` argument.
    ModeArgument,
}

/// Looks up a process's executable name (the basename of `argv[0]`).
pub(crate) fn binary(name: &str) -> Option<(Product, BinaryKind)> {
    use BinaryKind::{Fixed, ModeArgument};
    use Product::{Barrier, Deskflow, InputLeap, Synergy};
    use Role::{Client, Server};
    let found = match name {
        "deskflow-core" => (Deskflow, ModeArgument),
        "deskflow-server" => (Deskflow, Fixed(Server)),
        "deskflow-client" => (Deskflow, Fixed(Client)),
        "synergy-core" | "synergy-stream-core" => (Synergy, ModeArgument),
        "synergys" => (Synergy, Fixed(Server)),
        "synergyc" => (Synergy, Fixed(Client)),
        "input-leaps" => (InputLeap, Fixed(Server)),
        "input-leapc" => (InputLeap, Fixed(Client)),
        "barriers" => (Barrier, Fixed(Server)),
        "barrierc" => (Barrier, Fixed(Client)),
        _ => return None,
    };
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_binaries_fix_the_role() {
        let cases = [
            ("deskflow-server", Product::Deskflow, Role::Server),
            ("deskflow-client", Product::Deskflow, Role::Client),
            ("synergys", Product::Synergy, Role::Server),
            ("synergyc", Product::Synergy, Role::Client),
            ("input-leaps", Product::InputLeap, Role::Server),
            ("input-leapc", Product::InputLeap, Role::Client),
            ("barriers", Product::Barrier, Role::Server),
            ("barrierc", Product::Barrier, Role::Client),
        ];
        for (name, product, role) in cases {
            assert_eq!(
                binary(name),
                Some((product, BinaryKind::Fixed(role))),
                "{name}"
            );
        }
    }

    #[test]
    fn core_binaries_take_a_mode_argument() {
        for (name, product) in [
            ("deskflow-core", Product::Deskflow),
            ("synergy-core", Product::Synergy),
            ("synergy-stream-core", Product::Synergy),
        ] {
            assert_eq!(
                binary(name),
                Some((product, BinaryKind::ModeArgument)),
                "{name}"
            );
        }
    }

    #[test]
    fn guis_daemons_and_strangers_are_not_core_binaries() {
        for name in [
            "deskflow",
            "deskflow-daemon",
            "barrier",
            "barrierd",
            "input-leap",
            "input-leapd",
            "synergy",
            "synergyd",
            "Barriers",
            "",
            "bash",
        ] {
            assert_eq!(binary(name), None, "{name}");
        }
    }

    #[test]
    fn default_logs_resolve_relative_paths_against_home() {
        let home = Path::new("/home/u");
        let root = Path::new("/");
        assert_eq!(
            Product::Deskflow.default_logs(home, root),
            [
                PathBuf::from("/home/u/deskflow.log"),
                PathBuf::from("/home/u/.local/state/Deskflow/deskflow.log"),
            ]
        );
        assert_eq!(
            Product::Synergy.default_logs(home, root),
            [
                PathBuf::from("/home/u/.config/Synergy/synergy.log"),
                PathBuf::from("/home/u/synergy.log"),
                PathBuf::from("/home/u/synergy-stream.log"),
                PathBuf::from("/var/log/synergy.log"),
            ]
        );
        assert_eq!(
            Product::InputLeap.default_logs(home, root),
            [PathBuf::from("/var/log/input-leap.log")]
        );
        assert_eq!(
            Product::Barrier.default_logs(home, root),
            [PathBuf::from("/var/log/barrier.log")]
        );
    }

    #[test]
    fn absolute_defaults_resolve_against_the_root() {
        let logs = Product::Barrier.default_logs(Path::new("/h"), Path::new("/fixture"));
        assert_eq!(logs, [PathBuf::from("/fixture/var/log/barrier.log")]);
    }

    #[test]
    fn names_display() {
        let names: Vec<String> = Product::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(names, ["Deskflow", "Synergy", "Input Leap", "Barrier"]);
    }
}
