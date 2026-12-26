//! The cabbie configuration model and its validation.
//!
//! This crate owns everything about reading the config tree: `settings.toml`,
//! `groups.toml`, `keymaps/*.toml` and `modmaps/*.toml`, merging the shipped
//! tree with the user tree by filename, and reporting errors with their file,
//! line and column. It performs no I/O beyond reading config files and has no
//! knowledge of devices or the engine's runtime state.

#[macro_use]
mod names;

mod parse;

pub mod action;
pub mod chord;
pub mod condition;
pub mod config;
pub mod context;
pub mod devices;
pub mod error;
pub mod features;
pub mod keymap;
pub mod keys;
pub mod options;
pub mod pattern;
pub mod settings;
pub mod state;
pub mod text;
pub mod timeouts;
mod tree;
pub mod version;

pub use action::{Action, Builtin, LatchThen, SetValue, TextValue};
pub use chord::{InputCombo, Mods, OutputChord, OutputMod, Role, Roles};
pub use condition::{Condition, Facts};
pub use config::{Config, Source, Sources};
pub use context::{Context, Contexts, KbType, KbTypes};
pub use devices::{DeviceMatch, DeviceOverride, DeviceRules};
pub use error::{Error, Errors, Location};
pub use features::{Feature, Features};
pub use keymap::{Keymap, ModTarget, Modmap, ModmapKind, Multipurpose, Origin};
pub use keys::Key;
pub use options::{Launcher, Notifications, ScreenFocus};
pub use pattern::{Focus, Group, GroupKind, Groups, Matcher, Pattern, Rule};
pub use settings::{Setting, SettingValue, Settings};
pub use state::{Reset, StateDecl, StateId, StateKind, StateValue, States};
pub use text::{Keystroke, us_keystroke};
pub use timeouts::{Throttle, TimeoutOverride, TimeoutValues, Timeouts};
pub use tree::{check, default_roots, load};
pub use version::{Cmp, Comparison, VersionReq};

use std::path::{Path, PathBuf};

/// Directory the shipped config tree is installed to.
pub const SHIPPED_ROOT: &str = "/usr/share/escapefromny/keys";

/// Location of the user config tree, relative to the user's home directory.
pub const USER_ROOT_IN_HOME: &str = ".config/escapefromny/keys";

/// Global settings file, at the root of a config tree.
pub const SETTINGS_FILE: &str = "settings.toml";

/// Named pattern groups file, at the root of a config tree.
pub const GROUPS_FILE: &str = "groups.toml";

/// Directory of keymap files, at the root of a config tree.
pub const KEYMAPS_DIR: &str = "keymaps";

/// Directory of modmap files, at the root of a config tree.
pub const MODMAPS_DIR: &str = "modmaps";

/// The top-level key that states a config file's format version.
pub const FORMAT_KEY: &str = "format";

/// The format versions of `settings.toml`, `groups.toml`, keymap and modmap
/// files this cabbie reads. A file without `format` reads as format 1; a
/// file with any other `format` is an error and is not read.
pub const FORMATS: &[i64] = &[1];

/// Returns the shipped config tree root.
pub fn shipped_root() -> &'static Path {
    Path::new(SHIPPED_ROOT)
}

/// Returns the user config tree root for the given home directory.
pub fn user_root(home: &Path) -> PathBuf {
    home.join(USER_ROOT_IN_HOME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_root_is_absolute() {
        assert!(shipped_root().is_absolute());
        assert_eq!(shipped_root(), Path::new("/usr/share/escapefromny/keys"));
    }

    #[test]
    fn user_root_is_under_home() {
        let root = user_root(Path::new("/home/someone"));
        assert_eq!(root, Path::new("/home/someone/.config/escapefromny/keys"));
        assert!(root.starts_with("/home/someone"));
    }

    #[test]
    fn user_root_with_trailing_slash_home() {
        assert_eq!(
            user_root(Path::new("/home/someone/")),
            Path::new("/home/someone/.config/escapefromny/keys")
        );
    }

    #[test]
    fn tree_entries_are_relative_and_distinct() {
        let entries = [SETTINGS_FILE, GROUPS_FILE, KEYMAPS_DIR, MODMAPS_DIR];
        for entry in entries {
            assert!(Path::new(entry).is_relative(), "{entry} must be relative");
        }
        for (i, a) in entries.iter().enumerate() {
            for b in &entries[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
