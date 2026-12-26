//! The app's homepage, from its AppStream metainfo file, for the Help menu.

use std::path::{Path, PathBuf};

/// The directories metainfo files live in: `metainfo` and the older
/// `appdata` under each of `$XDG_DATA_DIRS` (default `/usr/local/share` and
/// `/usr/share`).
pub(crate) fn metainfo_dirs() -> Vec<PathBuf> {
    metainfo_dirs_from(std::env::var("XDG_DATA_DIRS").ok().as_deref())
}

pub(crate) fn metainfo_dirs_from(xdg_data_dirs: Option<&str>) -> Vec<PathBuf> {
    xdg_data_dirs
        .filter(|s| !s.is_empty())
        .unwrap_or("/usr/local/share:/usr/share")
        .split(':')
        .filter(|d| !d.is_empty())
        .flat_map(|d| [Path::new(d).join("metainfo"), Path::new(d).join("appdata")])
        .collect()
}

/// The homepage named in the first metainfo file found for `app_id` in
/// `dirs`, if any. App ids that could leave the directory are refused.
pub(crate) fn find_homepage(app_id: &str, dirs: &[PathBuf]) -> Option<String> {
    let valid = !app_id.is_empty()
        && !app_id.starts_with('.')
        && app_id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !valid {
        return None;
    }
    let names = [
        format!("{app_id}.metainfo.xml"),
        format!("{app_id}.appdata.xml"),
        format!("{app_id}.desktop.metainfo.xml"),
        format!("{app_id}.desktop.appdata.xml"),
    ];
    dirs.iter()
        .flat_map(|dir| names.iter().map(move |n| dir.join(n)))
        .find_map(|path| std::fs::read_to_string(path).ok())
        .and_then(|xml| parse_homepage(&xml))
}

/// The text of the first `<url type="homepage">` element, if it is an
/// http(s) URL.
pub(crate) fn parse_homepage(xml: &str) -> Option<String> {
    let mut rest = xml;
    while let Some(start) = rest.find("<url") {
        rest = &rest[start + 4..];
        let tag_end = rest.find('>')?;
        let attrs = &rest[..tag_end];
        let body = &rest[tag_end + 1..];
        let is_homepage = attrs.starts_with(char::is_whitespace)
            && (attrs.contains("type=\"homepage\"") || attrs.contains("type='homepage'"));
        if is_homepage {
            let end = body.find("</url>")?;
            let url = unescape(body[..end].trim());
            return (url.starts_with("https://") || url.starts_with("http://")).then_some(url);
        }
        rest = body;
    }
    None
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
