//! Finds an icon's file by its name, in the icon themes and where the app
//! says its own are.
use std::path::{Path, PathBuf};

use super::picture::SIDE;
use crate::run::output;

/// Folders of an app's own icons are looked through this deep, and no more
/// than this many files.
const DEEP: usize = 4;
const MANY: usize = 2000;

#[derive(Clone, Debug)]
pub struct Themes {
    /// Where themes are, first to last.
    bases: Vec<PathBuf>,
    /// The theme in use.
    name: String,
}

impl Themes {
    pub fn new() -> Themes {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
        let data = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let mut bases = vec![home.join(".local/share/icons"), home.join(".icons")];
        bases.extend(data.split(':').map(|d| Path::new(d).join("icons")));
        let name = output(&["gsettings", "get", "org.gnome.desktop.interface", "icon-theme"]).trim_matches('\'').to_string();
        Themes { bases, name }
    }

    /// The file for icon `name`. `own` is the app's own folder, or empty.
    pub fn find(&self, name: &str, own: &str) -> Option<PathBuf> {
        if name.is_empty() {
            return None;
        }
        if name.starts_with('/') {
            return Some(PathBuf::from(name)).filter(|p| p.is_file());
        }
        if own.starts_with('/')
            && let Some(found) = in_folder(Path::new(own), name) {
                return Some(found);
            }
        self.in_themes(name).or_else(|| self.in_themes(name.strip_suffix("-symbolic")?))
    }

    fn in_themes(&self, name: &str) -> Option<PathBuf> {
        // Taken from the end: the theme in use, and hicolor after all others.
        let mut todo = vec!["hicolor".to_string(), self.name.clone()];
        let mut seen: Vec<String> = vec![];
        while let Some(theme) = todo.pop() {
            if theme.is_empty() || seen.contains(&theme) {
                continue;
            }
            let index = self.bases.iter().find_map(|b| std::fs::read_to_string(b.join(&theme).join("index.theme")).ok()).unwrap_or_default();
            let index = Index::parse(&index);
            if let Some(found) = self.in_theme(&theme, &index, name) {
                return Some(found);
            }
            seen.push(theme);
            // The first parent, and all of its own, before the second.
            todo.extend(index.inherits.into_iter().rev().filter(|t| t != "hicolor"));
        }
        let loose = |ext| PathBuf::from(format!("/usr/share/pixmaps/{name}.{ext}"));
        ["svg", "png"].map(loose).into_iter().find(|p| p.is_file())
    }

    fn in_theme(&self, theme: &str, index: &Index, name: &str) -> Option<PathBuf> {
        let mut found: Vec<(u32, PathBuf)> = vec![];
        for (dir, size) in &index.folders {
            for base in &self.bases {
                for ext in ["svg", "png"] {
                    let path = base.join(theme).join(dir).join(format!("{name}.{ext}"));
                    if path.is_file() {
                        found.push((misfit(*size, ext == "svg"), path));
                    }
                }
            }
        }
        found.into_iter().min_by_key(|f| f.0).map(|f| f.1)
    }
}

impl Default for Themes {
    fn default() -> Themes {
        Themes::new()
    }
}

/// How badly an icon made for `size` pixels suits the bar. Any drawing beats
/// a bitmap, and one made for small sizes has the right amount of detail.
fn misfit(size: u32, drawing: bool) -> u32 {
    if drawing {
        size.abs_diff(22)
    } else if size >= SIDE {
        10_000 + size - SIDE
    } else {
        20_000 + SIDE - size
    }
}

#[derive(Debug, Default, PartialEq)]
struct Index {
    inherits: Vec<String>,
    /// Each folder, and the pixels its icons are made for.
    folders: Vec<(String, u32)>,
}

impl Index {
    fn parse(text: &str) -> Index {
        let mut index = Index::default();
        // The folder being described, its size and its scale.
        let mut at: Option<(String, u32, u32)> = None;
        for line in text.lines().map(str::trim).chain(["[]"]) {
            if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                index.folders.extend(at.take().map(|(dir, size, scale)| (dir, size * scale)));
                at = (section != "Icon Theme").then(|| (section.to_string(), 0, 1));
                continue;
            }
            let Some((key, value)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else { continue };
            match (&mut at, key) {
                (None, "Inherits") => index.inherits = value.split(',').map(|t| t.trim().to_string()).collect(),
                (Some(at), "Size") => at.1 = value.parse().unwrap_or(0).min(4096),
                (Some(at), "Scale") => at.2 = value.parse().unwrap_or(1).clamp(1, 8),
                _ => {}
            }
        }
        index
    }
}

/// `name`, with or without its ending, somewhere in the app's own `folder`.
fn in_folder(folder: &Path, name: &str) -> Option<PathBuf> {
    let fits = |p: &Path| {
        p.file_name().is_some_and(|f| f == name)
            || (p.file_stem().is_some_and(|s| s == name) && p.extension().is_some_and(|e| e == "svg" || e == "png"))
    };
    let (mut level, mut left) = (vec![folder.to_path_buf()], MANY);
    for _ in 0..DEEP {
        let mut deeper = vec![];
        for entry in level.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
            left = left.checked_sub(1)?;
            let path = entry.path();
            if path.is_dir() {
                deeper.push(path);
            } else if fits(&path) {
                return Some(path);
            }
        }
        level = deeper;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn themes() -> (tempfile::TempDir, Themes) {
        let dir = tempfile::tempdir().unwrap();
        let at = |p: &str| dir.path().join(p);
        put(&at("Mine/index.theme"), "[Icon Theme]\nName=Mine\nInherits=Mother, Other\n[16/x]\nSize=16\n[24@2/x]\nSize=24\nScale=2\n[big/x]\nSize=256\n");
        put(&at("Mother/index.theme"), "[Icon Theme]\nInherits=Mine\n[p]\nSize=16\n");
        put(&at("hicolor/index.theme"), "[Icon Theme]\n[48/apps]\nSize=48\n[scalable/apps]\nSize=128\n");
        let themes = Themes { bases: vec![dir.path().to_path_buf()], name: "Mine".into() };
        (dir, themes)
    }

    #[test]
    fn picks_what_suits_the_bar() {
        let (dir, t) = themes();
        let at = |p: &str| dir.path().join(p);
        for p in ["Mine/16/x/a.png", "Mine/24@2/x/a.png", "Mine/big/x/a.png"] {
            put(&at(p), "");
        }
        assert_eq!(t.find("a", ""), Some(at("Mine/24@2/x/a.png")), "the smallest bitmap that is big enough");
        put(&at("Mine/big/x/a.svg"), "");
        assert_eq!(t.find("a", ""), Some(at("Mine/big/x/a.svg")), "a drawing, even so");
        put(&at("Mine/16/x/a.svg"), "");
        assert_eq!(t.find("a", ""), Some(at("Mine/16/x/a.svg")), "one with less detail, better");
    }

    #[test]
    fn asks_the_parents_and_hicolor_last() {
        let (dir, t) = themes();
        let at = |p: &str| dir.path().join(p);
        put(&at("hicolor/48/apps/b.png"), "");
        assert_eq!(t.find("b", ""), Some(at("hicolor/48/apps/b.png")));
        put(&at("Mother/p/b.png"), "");
        assert_eq!(t.find("b", ""), Some(at("Mother/p/b.png")));
        assert_eq!(t.find("b-symbolic", ""), Some(at("Mother/p/b.png")), "the coloured one, for want of a symbolic one");
        assert_eq!(t.find("nowhere", ""), None);
        assert_eq!(t.find("", ""), None);
    }

    #[test]
    fn an_apps_own_folder_comes_first() {
        let (dir, t) = themes();
        let own = dir.path().join("own");
        put(&dir.path().join("Mother/p/b.png"), "");
        put(&own.join("hicolor/24x24/apps/b.png"), "");
        put(&own.join("c.v1.png"), "");
        let own_text = own.to_str().unwrap();
        assert_eq!(t.find("b", own_text), Some(own.join("hicolor/24x24/apps/b.png")));
        assert_eq!(t.find("c.v1", own_text), Some(own.join("c.v1.png")));
        assert_eq!(t.find("c.v1.png", own_text), Some(own.join("c.v1.png")));
        let whole = own.join("c.v1.png");
        assert_eq!(t.find(whole.to_str().unwrap(), ""), Some(whole));
        assert_eq!(t.find("/no/such.png", ""), None);
    }
}
