//! Reading/writing `menubar/tray.toml` and querying live StatusNotifierWatcher items.

mod live;
mod watch;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};

pub use live::{LiveTrayItem, discover_live_items, discover_live_items_async};
pub use watch::watch_live_items;

/// Keeps a filesystem watcher alive for `tray.toml` changes.
#[derive(Debug)]
pub struct TrayWatcher {
    rx: async_channel::Receiver<()>,
    _watcher: RecommendedWatcher,
}

impl TrayWatcher {
    /// Receiver notified whenever `tray.toml`'s directory sees a non-access event.
    pub fn receiver(&self) -> &async_channel::Receiver<()> {
        &self.rx
    }
}

/// Watches `path`'s parent directory for changes to `tray.toml` (creating parent dirs if needed).
pub fn watch(path: &Path) -> Result<TrayWatcher> {
    let dir = parent_dir(path);
    std::fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let (tx, rx) = async_channel::bounded(1);
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        if event.is_ok_and(|e| !e.kind.is_access()) {
            let _ = tx.try_send(());
        }
    })
    .context("failed to start tray.toml watcher")?;
    watcher
        .watch(dir, RecursiveMode::NonRecursive)
        .with_context(|| format!("failed to watch {}", dir.display()))?;
    Ok(TrayWatcher {
        rx,
        _watcher: watcher,
    })
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Persistent per-app tray icon configuration stored in `~/.config/escapefromny/menubar/tray.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrayConfig {
    pub keep_color: Vec<String>,
    pub hide: Vec<String>,
}

/// Resolves the default `tray.toml` path (`$XDG_CONFIG_HOME` or `$HOME/.config`).
pub fn default_path() -> PathBuf {
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let config = var("XDG_CONFIG_HOME")
        .or_else(|| Some(var("HOME")?.join(".config")))
        .unwrap_or_default();
    config.join("escapefromny/menubar/tray.toml")
}

impl TrayConfig {
    /// Loads `tray.toml`. A missing file returns an empty default config.
    pub fn load(path: &Path) -> Result<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).with_context(|| format!("failed to read {}", path.display())),
        };
        toml::from_str(&text).with_context(|| format!("failed to parse {}", path.display()))
    }

    /// Loads `tray.toml`, falling back to empty defaults on error.
    pub fn load_or_default(path: &Path) -> Self {
        Self::load(path).unwrap_or_default()
    }

    /// Atomically writes `tray.toml` (creates parent dirs, writes unique sibling temp file,
    /// syncs, and renames into place).
    pub fn save(&self, path: &Path) -> Result<()> {
        let parent = parent_dir(path);
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
        let contents = toml::to_string_pretty(self).context("failed to serialize tray.toml")?;
        atomic_write(path, parent, contents.as_bytes())
    }

    /// Whether any name in `names` is listed in `keep_color` (case-insensitive whole match).
    pub fn is_keep_color(&self, names: &[&str]) -> bool {
        matches_any(&self.keep_color, names)
    }

    /// Whether any name in `names` is listed in `hide` (case-insensitive whole match).
    pub fn is_hidden(&self, names: &[&str]) -> bool {
        matches_any(&self.hide, names)
    }

    /// Sets `keep_color` for `key`, deduplicating case-insensitively.
    pub fn set_keep_color(&mut self, key: &str, enabled: bool) {
        set_entry(&mut self.keep_color, &[key], key, enabled);
    }

    /// Sets `hide` for `key`, deduplicating case-insensitively.
    pub fn set_hidden(&mut self, key: &str, enabled: bool) {
        set_entry(&mut self.hide, &[key], key, enabled);
    }

    /// Sets `keep_color` matching any of `names` (removing all matches when disabling,
    /// or inserting `fallback_key` if not already present when enabling).
    pub fn set_keep_color_for(&mut self, names: &[&str], fallback_key: &str, enabled: bool) {
        set_entry(&mut self.keep_color, names, fallback_key, enabled);
    }

    /// Sets `hide` matching any of `names`.
    pub fn set_hidden_for(&mut self, names: &[&str], fallback_key: &str, enabled: bool) {
        set_entry(&mut self.hide, names, fallback_key, enabled);
    }

    /// Removes `key` from both `keep_color` and `hide` (case-insensitive).
    pub fn remove_entry(&mut self, key: &str) {
        let lower = key.trim().to_lowercase();
        if lower.is_empty() {
            return;
        }
        self.keep_color.retain(|item| item.to_lowercase() != lower);
        self.hide.retain(|item| item.to_lowercase() != lower);
    }

    /// All distinct configured keys across `keep_color` and `hide`, case-insensitively
    /// deduplicated and sorted alphabetically.
    pub fn configured_keys(&self) -> Vec<String> {
        let mut seen = Vec::<String>::new();
        for key in self.hide.iter().chain(self.keep_color.iter()) {
            let trimmed = key.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !seen
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(trimmed))
            {
                seen.push(trimmed.to_owned());
            }
        }
        seen.sort_by_key(|a| a.to_lowercase());
        seen
    }
}

fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn matches_any(list: &[String], names: &[&str]) -> bool {
    list.iter().any(|entry| {
        let e = entry.trim().to_lowercase();
        !e.is_empty()
            && names
                .iter()
                .any(|n| !n.trim().is_empty() && n.trim().to_lowercase() == e)
    })
}

fn set_entry(list: &mut Vec<String>, names: &[&str], fallback_key: &str, enabled: bool) {
    let needles: Vec<String> = names
        .iter()
        .map(|n| n.trim().to_lowercase())
        .filter(|n| !n.is_empty())
        .collect();
    if enabled {
        if !matches_any(list, names) {
            let key = fallback_key.trim();
            if !key.is_empty() {
                list.push(key.to_owned());
            }
        }
    } else if !needles.is_empty() {
        list.retain(|entry| !needles.contains(&entry.trim().to_lowercase()));
    }
}

fn atomic_write(path: &Path, parent: &Path, bytes: &[u8]) -> Result<()> {
    let pid = std::process::id();
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".tray.toml.tmp.{pid}.{seq}"));
    let write_res = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
            .with_context(|| format!("failed to create temp file {}", tmp_path.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err)
            .with_context(|| format!("failed to rename temp file to {}", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_atomically_creating_parents() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/menubar/tray.toml");
        assert_eq!(TrayConfig::load(&path).unwrap(), TrayConfig::default());

        let mut cfg = TrayConfig::default();
        cfg.set_keep_color("RustDesk", true);
        cfg.set_keep_color("rustdesk", true);
        cfg.set_hidden("Slack", true);
        cfg.save(&path).unwrap();

        let reloaded = TrayConfig::load(&path).unwrap();
        assert_eq!(reloaded.keep_color, vec!["RustDesk"]);
        assert_eq!(reloaded.hide, vec!["Slack"]);
        assert!(reloaded.is_keep_color(&["", "rustdesk"]));
        assert!(reloaded.is_hidden(&["SLACK"]));
        assert_eq!(reloaded.configured_keys(), vec!["RustDesk", "Slack"]);
    }

    #[test]
    fn toggle_and_remove_handle_case_insensitive_matches() {
        let mut cfg = TrayConfig {
            keep_color: vec!["RustDesk".into(), "Discord".into()],
            hide: vec!["discord".into()],
        };
        cfg.set_keep_color_for(&["rustdesk-id", "RustDesk"], "rustdesk-id", false);
        assert_eq!(cfg.keep_color, vec!["Discord"]);
        cfg.remove_entry("DISCORD");
        assert!(cfg.keep_color.is_empty());
        assert!(cfg.hide.is_empty());
    }

    #[test]
    fn resolves_dot_for_bare_relative_filename() {
        assert_eq!(parent_dir(Path::new("tray.toml")), Path::new("."));
        assert_eq!(parent_dir(Path::new("/a/b/tray.toml")), Path::new("/a/b"));
    }
}
