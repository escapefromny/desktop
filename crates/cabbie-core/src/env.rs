//! The desktop, distro and desktop version that `when` clauses test
//! (keys.md, Focus and context; inventory settings.md).
//!
//! Everything here is a pure function over what the daemon reads: the
//! environment, `/etc/os-release`, `/etc/lsb-release` and version strings.
//! The daemon does the reading.

#[cfg(test)]
mod tests;

/// The values `desktop`, `distro` and `desktop_version` are tested against.
/// Names are lower case; empty when unknown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    pub desktop: String,
    pub distro: String,
    pub desktop_version: Option<u32>,
}

/// Desktop names by a substring the session's desktop entry contains, in
/// the order they are tried. `unity` is tried before all of them.
const DESKTOPS: &[(&[&str], &str)] = &[
    (&["anduinos", "gnome", "ubuntu", "zorin"], "gnome"),
    (&["budgie"], "budgie"),
    (&["cinnamon"], "cinnamon"),
    (&["cosmic"], "cosmic"),
    (&["dde"], "dde"),
    (&["deepin"], "deepin"),
    (&["enlightenment"], "enlightenment"),
    (&["hyprland"], "hyprland"),
    (&["icewm"], "icewm"),
    (&["kde", "plasma"], "kde"),
    (&["mate"], "mate"),
    (&["miracle-wm"], "miracle-wm"),
    (&["nebide"], "nebide"),
    (&["pantheon"], "pantheon"),
    (&["pop"], "pop"),
    (&["sway"], "sway"),
    (&["default", "trinity"], "trinity"),
    (&["xfce"], "xfce"),
];

/// The variables the desktop is read from, in order (Brandon's S6
/// decision: the source's fallbacks, without its Wayfire socket check).
pub const DESKTOP_VARS: [&str; 3] = [
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_DESKTOP",
    "DESKTOP_SESSION",
];

/// The desktop name from the environment: the first of [`DESKTOP_VARS`]
/// that is set and not empty, normalized by [`normalize_desktop`]. `var`
/// reads one variable.
pub fn desktop_from_env(var: impl Fn(&str) -> Option<String>) -> String {
    DESKTOP_VARS
        .iter()
        .find_map(|name| var(name).filter(|v| !v.trim().is_empty()))
        .map(|v| normalize_desktop(&v))
        .unwrap_or_default()
}

/// Normalizes a desktop value such as `ubuntu:GNOME`: only its first
/// `:`-separated entry counts; anything containing `unity` is `unity`; an
/// entry containing a known name is that desktop (`X-Cinnamon` is
/// `cinnamon`); anything else is the entry itself, lower-cased.
pub fn normalize_desktop(value: &str) -> String {
    let entry = value.split(':').next().unwrap_or("").trim().to_lowercase();
    if entry.contains("unity") {
        return "unity".into();
    }
    DESKTOPS
        .iter()
        .find(|(needles, _)| needles.iter().any(|n| entry.contains(n)))
        .map_or(entry.clone(), |&(_, name)| name.to_owned())
}

/// Distro IDs that are normalized, by a pattern matched against the whole
/// ID. Each pattern is a prefix, optionally followed by `*` (any text).
const DISTROS: &[(&str, &str, &str)] = &[
    // (prefix, rest after a run of any text, result)
    ("debian", "*", "debian"),
    ("fedora", "*", "fedora"),
    ("kde", "neon", "neon"),
    ("linux", "mint", "mint"),
    ("manjaro", "", "manjaro"),
    ("red", "hat*", "rhel"),
    ("rocky", "*", "rocky"),
    ("ubuntu", "", "ubuntu"),
    ("zorin", "*", "zorin"),
];

/// Whether `id` is `prefix`, then any text, then `rest` (`rest` ending in
/// `*` allows anything after it; an empty `rest` means `id` is exactly
/// `prefix`).
fn shaped(id: &str, prefix: &str, rest: &str) -> bool {
    let Some(tail) = id.strip_prefix(prefix) else {
        return false;
    };
    match rest {
        "" => tail.is_empty(),
        "*" => true,
        r => match r.strip_suffix('*') {
            Some(word) => tail.contains(word),
            None => tail.ends_with(r),
        },
    }
}

/// Normalizes a distro ID, ignoring case: `linuxmint` is `mint`,
/// `debian…` is `debian`, `red…hat…` is `rhel`, and so on (inventory
/// settings.md). Anything else is the ID itself, lower-cased.
pub fn normalize_distro(id: &str) -> String {
    let id = id.trim().to_lowercase();
    DISTROS
        .iter()
        .find(|&&(prefix, rest, _)| shaped(&id, prefix, rest))
        .map_or(id.clone(), |&(_, _, name)| name.to_owned())
}

/// The value of `key` in an os-release style file (`KEY=value`, values
/// optionally quoted). An empty value counts as missing.
fn release_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (k, v) = line.trim().split_once('=')?;
        if k.trim() != key {
            return None;
        }
        let v = v.trim();
        let v = v
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| v.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(v);
        (!v.trim().is_empty()).then_some(v)
    })
}

/// The distro from `/etc/os-release` (`ID`, else `NAME`, else
/// `PRETTY_NAME`), else from `/etc/lsb-release` (`DISTRIB_ID`), normalized
/// by [`normalize_distro`]. Empty when neither file names one.
pub fn distro_from_release(os_release: Option<&str>, lsb_release: Option<&str>) -> String {
    let from_os = os_release.and_then(|t| {
        ["ID", "NAME", "PRETTY_NAME"]
            .iter()
            .find_map(|k| release_value(t, k))
    });
    from_os
        .or_else(|| lsb_release.and_then(|t| release_value(t, "DISTRIB_ID")))
        .map(normalize_distro)
        .unwrap_or_default()
}

/// The first run of ASCII digits in `text`, as a number.
fn first_number(text: &str) -> Option<u32> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let digits: &str = &text[start..];
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    digits[..end].parse().ok()
}

/// The desktop's major version: for `gnome`, from the output of
/// `gnome-shell --version` (`GNOME Shell 49.1` is 49); for `kde`, from
/// `KDE_SESSION_VERSION`. `None` for other desktops or when the value has
/// no number.
pub fn desktop_version(
    desktop: &str,
    gnome_shell_version: Option<&str>,
    kde_session_version: Option<&str>,
) -> Option<u32> {
    match desktop {
        "gnome" => gnome_shell_version.and_then(first_number),
        "kde" => kde_session_version.and_then(first_number),
        _ => None,
    }
}
