use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[cfg(test)]
use super::format::{config_to_menuitems, AppConfig};
#[cfg(test)]
use crate::model::MenuItem;

/// Build a candidate filename list for an app and find the first matching JSON
/// config file in `config_dir`.
///
/// Tries multiple candidate names in priority order:
///   1. Full app_id (and its lowercase variant)
///   2. Last dotted segment of app_id (and lowercase)
///   3. display_name if provided (and lowercase)
///
/// Scans `config_dir` once, building a case-insensitive filename map (excluding
/// `names.json`). Returns the first matching file's path, or None if the
/// directory can't be read or no candidate matches.
pub(crate) fn find_config_by_candidates(
    app_id: &str,
    display_name: Option<&str>,
    config_dir: &Path,
) -> Option<PathBuf> {
    // Build candidate list in priority order, deduplicated (preserving order).
    let mut candidates: Vec<String> = Vec::new();
    let push = |s: String, seen: &mut Vec<String>| {
        if !seen.contains(&s) {
            seen.push(s);
        }
    };

    push(app_id.to_string(), &mut candidates);
    push(app_id.to_lowercase(), &mut candidates);

    let last_seg = app_id.rsplit('.').next().unwrap_or(app_id);
    push(last_seg.to_string(), &mut candidates);
    push(last_seg.to_lowercase(), &mut candidates);

    if let Some(name) = display_name {
        push(name.to_string(), &mut candidates);
        push(name.to_lowercase(), &mut candidates);
    }

    // Scan dir once, build map of lowercase filestem → full path.
    let entries = std::fs::read_dir(config_dir).ok()?;
    let mut file_map: HashMap<String, PathBuf> = HashMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let stem = match path.file_stem().and_then(|s| s.to_str()) {
            Some(s) => s,
            None => continue,
        };
        if stem.eq_ignore_ascii_case("names") {
            continue;
        }
        file_map.insert(stem.to_lowercase(), path);
    }

    // First hit wins.
    for candidate in &candidates {
        let key = candidate.to_lowercase();
        if let Some(path) = file_map.get(&key) {
            return Some(path.clone());
        }
    }

    None
}

/// Resolve a custom menu config for an app.
///
/// Returns None if the file can't be found, is malformed, or `defaults` is empty.
///
/// The lookup before M1b, now only the reference the legacy loader is
/// tested against (`config::curated`, `find_curated`, serves the daemon).
#[cfg(test)]
pub fn resolve_config(
    app_id: &str,
    display_name: Option<&str>,
    config_dir: &Path,
) -> Option<Vec<MenuItem>> {
    let path = find_config_by_candidates(app_id, display_name, config_dir)?;
    let content = std::fs::read_to_string(&path).ok()?;
    let config: AppConfig = serde_json::from_str(&content).ok()?;
    if config.defaults.is_empty() {
        return None;
    }
    Some(config_to_menuitems(config.defaults))
}
