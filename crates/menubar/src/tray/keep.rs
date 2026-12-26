//! Which apps' icons keep their colours, from `menubar/tray.toml` beside
//! EscapeFromNY's other settings:
//!
//! ```toml
//! keep_color = ["rustdesk"]
//! ```
//!
//! An app is given by its icon's title, which is in the log, or its name.
use std::path::{Path, PathBuf};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Deserialize;

use crate::log;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Keep {
    keep_color: Vec<String>,
}

/// Where the file is, by the environment.
pub fn file() -> PathBuf {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let config = var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config"))).unwrap_or_default();
    config.join("escapefromny/menubar/tray.toml")
}

impl Keep {
    /// Whether the icon with one of these `names` does.
    pub fn has(&self, names: &[&str]) -> bool {
        self.keep_color.iter().any(|k| names.iter().any(|n| !n.is_empty() && n.to_lowercase() == k.to_lowercase()))
    }

    /// None if it is not to be understood. No file is an empty one.
    pub fn read(file: &Path) -> Option<Keep> {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Keep::default()),
            Err(e) => {
                log::line(format_args!("cannot read {}: {e}", file.display()));
                return None;
            }
        };
        toml::from_str(&text).map_err(|e| log::line(format_args!("{} is not as it should be: {e}", file.display()))).ok()
    }
}

/// Calls `changed` whenever `file` may have, for as long as what this returns
/// is kept.
pub fn watch(file: &Path, changed: impl Fn() + Send + 'static) -> notify::Result<RecommendedWatcher> {
    // The folder, as editors put a new file in the old one's place.
    let dir = file.parent().unwrap_or(Path::new("/"));
    std::fs::create_dir_all(dir)?;
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // Being read is no change, and would go on forever.
        if event.is_ok_and(|e| !e.kind.is_access()) {
            changed();
        }
    })?;
    watcher.watch(dir, RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_an_app_by_either_name() {
        let keep = Keep { keep_color: vec!["RustDesk".into(), String::new()] };
        assert!(keep.has(&["tray-icon tray app rustdesk", "rustdesk"]));
        assert!(!keep.has(&["tray-icon tray app rustdesk", ""]), "whole names only, and no name is none");
        assert!(!Keep::default().has(&["rustdesk"]));
    }

    #[test]
    fn a_file_that_is_wrong_is_told_from_none() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tray.toml");
        assert_eq!(Keep::read(&file), Some(Keep::default()));
        std::fs::write(&file, "# whose\nkeep_color = [\n  \"a\",\n]\nlater = 1\n").unwrap();
        assert!(Keep::read(&file).unwrap().has(&["A"]));
        std::fs::write(&file, "").unwrap();
        assert_eq!(Keep::read(&file), Some(Keep::default()));
        std::fs::write(&file, "keep_color = [").unwrap();
        assert_eq!(Keep::read(&file), None);
    }
}
