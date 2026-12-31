//! Per-app tray icon rules from `menubar/tray.toml` beside EscapeFromNY's
//! other settings:
//!
//! ```toml
//! keep_color = ["rustdesk"]
//! hide = ["discord"]
//! ```
//!
//! An app is given by its icon's title, which is in the log, or its name.
use std::path::{Path, PathBuf};

use notify::event::{AccessKind, AccessMode, EventKind, ModifyKind};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Deserialize;

use crate::log;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Keep {
    #[serde(default)]
    keep_color: Vec<String>,
    #[serde(default)]
    hide: Vec<String>,
}

/// Where the file is, by the environment.
pub fn file() -> PathBuf {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let config = var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config"))).unwrap_or_default();
    config.join("escapefromny/menubar/tray.toml")
}

fn matches_any(list: &[String], names: &[&str]) -> bool {
    list.iter().any(|k| !k.is_empty() && names.iter().any(|n| !n.is_empty() && n.to_lowercase() == k.to_lowercase()))
}

impl Keep {
    /// Whether the icon with one of these `names` keeps its colours.
    pub fn has(&self, names: &[&str]) -> bool {
        matches_any(&self.keep_color, names)
    }

    /// Whether the icon with one of these `names` is hidden from the bar.
    pub fn hidden(&self, names: &[&str]) -> bool {
        matches_any(&self.hide, names)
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

/// Whether a file may now be read for what changed. While one is written it is
/// not whole: saving over it empties it first, which would say that there are
/// no rules. Being read is no change, and would go on forever.
fn whole(event: &Event) -> bool {
    match event.kind {
        EventKind::Access(kind) => kind == AccessKind::Close(AccessMode::Write),
        EventKind::Modify(ModifyKind::Data(_)) => false,
        // Nothing is written to a link.
        EventKind::Create(_) => event.paths.iter().any(|p| p.is_symlink()),
        _ => true,
    }
}

/// Calls `changed` whenever `file` may have, for as long as what this returns
/// is kept.
pub fn watch(file: &Path, changed: impl Fn() + Send + 'static) -> notify::Result<RecommendedWatcher> {
    // The folder, as editors put a new file in the old one's place.
    let dir = file.parent().unwrap_or(Path::new("/"));
    std::fs::create_dir_all(dir)?;
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        if event.is_ok_and(|e| whole(&e)) {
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
    fn tells_of_a_file_when_it_is_whole() {
        use std::io::Write;
        use std::time::Duration;
        let dir = tempfile::tempdir().unwrap();
        let (file, other) = (dir.path().join("in/tray.toml"), dir.path().join("other"));
        let (tell, told) = std::sync::mpsc::channel();
        let _watcher = watch(&file, move || { let _ = tell.send(()); }).unwrap();
        let quiet = || told.recv_timeout(Duration::from_millis(200)).is_err();
        let heard = || {
            let first = told.recv_timeout(Duration::from_secs(5)).is_ok();
            while !quiet() {}
            first
        };
        for which in ["new", "old"] {
            let mut slow = std::fs::File::create(&file).unwrap();
            assert!(quiet(), "a {which} one is empty at first");
            slow.write_all(b"hide = []").unwrap();
            assert!(quiet(), "a {which} one may not be whole yet");
            drop(slow);
            assert!(heard(), "a {which} one is written");
        }
        let _ = std::fs::read(&file).unwrap();
        assert!(quiet(), "it is only read");
        std::fs::write(&other, "hide = []").unwrap();
        std::fs::rename(&other, &file).unwrap();
        assert!(heard(), "another in its place");
        std::fs::remove_file(&file).unwrap();
        assert!(heard(), "it is gone");
        std::fs::write(&other, "hide = []").unwrap();
        std::os::unix::fs::symlink(&other, &file).unwrap();
        assert!(heard(), "a link is whole at once");
    }

    #[test]
    fn knows_an_app_by_either_name() {
        let keep = Keep { keep_color: vec!["RustDesk".into(), String::new()], hide: vec!["Discord".into(), String::new()] };
        assert!(keep.has(&["tray-icon tray app rustdesk", "rustdesk"]));
        assert!(!keep.has(&["tray-icon tray app rustdesk", ""]), "whole names only, and no name is none");
        assert!(!Keep::default().has(&["rustdesk"]));

        assert!(keep.hidden(&["discord-app", "discord"]));
        assert!(keep.hidden(&["DISCORD"]));
        assert!(!keep.hidden(&["discord-app", ""]), "whole names only, and no name is none");
        assert!(!keep.hidden(&["rustdesk"]));
        assert!(!Keep::default().hidden(&["discord"]));
    }

    #[test]
    fn a_file_that_is_wrong_is_told_from_none() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tray.toml");
        assert_eq!(Keep::read(&file), Some(Keep::default()));
        std::fs::write(&file, "# whose\nkeep_color = [\n  \"a\",\n]\nlater = 1\n").unwrap();
        let parsed = Keep::read(&file).unwrap();
        assert!(parsed.has(&["A"]));
        assert!(!parsed.hidden(&["A"]));

        std::fs::write(&file, "hide = [\"Dropbox\", \"Slack\"]\n").unwrap();
        let parsed = Keep::read(&file).unwrap();
        assert!(!parsed.has(&["dropbox"]));
        assert!(parsed.hidden(&["dropbox"]));
        assert!(parsed.hidden(&["SLACK"]));

        std::fs::write(&file, "keep_color = [\"RustDesk\"]\nhide = [\"Slack\"]\n").unwrap();
        let parsed = Keep::read(&file).unwrap();
        assert!(parsed.has(&["rustdesk"]));
        assert!(parsed.hidden(&["slack"]));
        assert!(!parsed.hidden(&["rustdesk"]));

        std::fs::write(&file, "").unwrap();
        assert_eq!(Keep::read(&file), Some(Keep::default()));
        std::fs::write(&file, "keep_color = [").unwrap();
        assert_eq!(Keep::read(&file), None);
        std::fs::write(&file, "hide = [").unwrap();
        assert_eq!(Keep::read(&file), None);
    }
}
