//! Find and read an app's `.desktop` file (the `[Desktop Entry]` group).

use std::path::{Path, PathBuf};

/// The keys the harvester needs from `[Desktop Entry]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    pub path: PathBuf,
    /// The desktop file id without `.desktop` (e.g. `org.gnome.TextEditor`).
    pub id: String,
    pub name: Option<String>,
    pub exec: Option<String>,
    pub try_exec: Option<String>,
    /// `X-Flatpak`: the app is a flatpak export.
    pub flatpak: Option<String>,
}

/// Undo the desktop-entry value escapes `\s \n \t \r \\`.
pub fn unescape_value(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            // Other escapes belong to Exec quoting: keep them for that step.
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Parse the `[Desktop Entry]` group. Other groups (`[Desktop Action x]`)
/// are ignored, and so are localized keys (`Name[de]`).
pub fn parse(text: &str, path: &Path) -> DesktopEntry {
    let id = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut e = DesktopEntry { path: path.to_path_buf(), id, ..Default::default() };
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = unescape_value(value.trim());
        let slot = match key.trim() {
            "Name" => &mut e.name,
            "Exec" => &mut e.exec,
            "TryExec" => &mut e.try_exec,
            "X-Flatpak" => &mut e.flatpak,
            _ => continue,
        };
        if slot.is_none() {
            *slot = Some(value);
        }
    }
    e
}

/// The `applications` directories for a list of XDG data directories.
pub fn application_dirs(data_dirs: &[PathBuf]) -> Vec<PathBuf> {
    data_dirs.iter().map(|d| d.join("applications")).collect()
}

/// Locate a desktop file: `query` is a path to one when it contains a
/// `/` (`./x.desktop` for one in the current directory), else a desktop
/// file id with or without `.desktop`, never resolved against the current
/// directory. Directories are searched in order (user first), each by
/// [`find_in_dir`], and as a last resort the id is compared
/// case-insensitively.
pub fn find(query: &str, app_dirs: &[PathBuf]) -> Option<PathBuf> {
    if query.contains('/') {
        let as_path = Path::new(query);
        return as_path.is_file().then(|| as_path.to_path_buf());
    }
    if query.is_empty() {
        return None;
    }
    let id = query.strip_suffix(".desktop").unwrap_or(query);
    let file = format!("{id}.desktop");
    if let Some(found) = app_dirs.iter().find_map(|dir| find_in_dir(dir, id)) {
        return Some(found);
    }
    let lower = file.to_lowercase();
    for dir in app_dirs {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        let mut hits: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().to_lowercase() == lower)
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        hits.sort();
        if let Some(h) = hits.into_iter().next() {
            return Some(h);
        }
    }
    None
}

/// The desktop file for `id` (without `.desktop`) in one `applications`
/// directory, as GLib's desktop-id lookup finds it: `id.desktop`, else a
/// file in a subdirectory whose path relative to `dir`, with each `/` made
/// a `-`, is the id (`a-b-c` matches `a/b-c.desktop`, `a-b/c.desktop` and
/// `a/b/c.desktop`). An id with a `/` or a NUL, or a path segment that is
/// empty, `.` or `..`, matches nothing.
pub fn find_in_dir(dir: &Path, id: &str) -> Option<PathBuf> {
    if id.is_empty() || id.contains(['/', '\0']) {
        return None;
    }
    let direct = dir.join(format!("{id}.desktop"));
    if direct.is_file() {
        return Some(direct);
    }
    for (i, _) in id.match_indices('-') {
        let (sub, rest) = (&id[..i], &id[i + 1..]);
        if matches!(sub, "" | "." | "..") {
            continue;
        }
        let sub_dir = dir.join(sub);
        if sub_dir.is_dir() {
            if let Some(found) = find_in_dir(&sub_dir, rest) {
                return Some(found);
            }
        }
    }
    None
}
