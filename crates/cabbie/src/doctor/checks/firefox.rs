//! Firefox's `ui.key.menuAccessKeyFocuses` (keys-defaults.md, Lessons):
//! when true, a lone Alt (Option) tap focuses the menu bar. Doctor reports
//! it for every profile it finds and never changes it.

use std::path::{Path, PathBuf};

use crate::doctor::parse::ini;
use crate::doctor::report::Finding;
use crate::doctor::system::System;

const NAME: &str = "firefox";
pub const PREF: &str = "ui.key.menuAccessKeyFocuses";

/// Where Firefox keeps `profiles.ini`, relative to the home directory:
/// the classic path, the Snap and Flatpak packages, and the XDG path
/// newer releases use.
const ROOTS: [&str; 4] = [
    ".mozilla/firefox",
    "snap/firefox/common/.mozilla/firefox",
    ".var/app/org.mozilla.firefox/.mozilla/firefox",
    ".config/mozilla/firefox",
];

/// The profile directories `profiles.ini` lists, resolved against `root`.
pub fn profiles(root: &Path, profiles_ini: &str) -> Vec<PathBuf> {
    ini::parse(profiles_ini)
        .iter()
        .filter(|s| s.name.starts_with("Profile"))
        .filter_map(|s| {
            let path = s.get("Path").filter(|p| !p.is_empty())?;
            Some(if s.get("IsRelative") == Some("0") {
                PathBuf::from(path)
            } else {
                root.join(path)
            })
        })
        .collect()
}

/// The value the last `user_pref("<PREF>", value);` line sets, if any.
pub fn pref_value(prefs: &str) -> Option<String> {
    let quoted = format!("\"{PREF}\"");
    prefs
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with("//"))
        .filter_map(|l| {
            let rest = l
                .strip_prefix("user_pref")?
                .trim_start()
                .strip_prefix('(')?;
            let rest = rest
                .trim_start()
                .strip_prefix(&quoted)?
                .trim_start()
                .strip_prefix(',')?;
            let (value, _) = rest.split_once(')')?;
            Some(value.trim().to_owned())
        })
        .next_back()
}

/// Whether the pref is false in this profile. `user.js` is applied over
/// `prefs.js` at startup, so it wins when it sets the pref.
fn is_false(sys: &dyn System, profile: &Path) -> bool {
    let read = |name| {
        sys.read_file(&profile.join(name))
            .ok()
            .and_then(|t| pref_value(&t))
    };
    read("user.js").or_else(|| read("prefs.js")).as_deref() == Some("false")
}

pub fn check(sys: &dyn System) -> Finding {
    let Some(home) = sys.home() else {
        return Finding::pass(NAME, "no home directory, so no Firefox profile to check");
    };
    let found: Vec<PathBuf> = ROOTS
        .iter()
        .map(|r| home.join(r))
        .flat_map(|root| {
            let text = sys
                .read_file(&root.join("profiles.ini"))
                .unwrap_or_default();
            profiles(&root, &text)
        })
        .collect();
    if found.is_empty() {
        return Finding::pass(NAME, "no Firefox profile found");
    }
    let unset: Vec<String> = found
        .iter()
        .filter(|p| !is_false(sys, p))
        .map(|p| p.display().to_string())
        .collect();
    if unset.is_empty() {
        return Finding::pass(
            NAME,
            format!("{PREF} is false in every profile ({})", found.len()),
        );
    }
    Finding::warn(
        NAME,
        format!(
            "{PREF} is not false in {}, so a lone Option tap focuses the menu bar",
            unset.join(", ")
        ),
        format!("set {PREF} to false in about:config (doctor does not change it)"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::fake::Fake;
    use crate::doctor::report::Status;

    const HOME: &str = "/home/u";
    const INI: &str = "[General]\nStartWithLastProfile=1\n\n[Profile0]\nName=default\nIsRelative=1\nPath=abc.default\n\n[Install4F96]\nDefault=abc.default\n";
    const OFF: &str = "user_pref(\"ui.key.menuAccessKeyFocuses\", false);\n";

    fn one_profile(prefs: Option<&str>, user: Option<&str>) -> Fake {
        let dir = "/home/u/.mozilla/firefox/abc.default";
        let mut sys = Fake::new()
            .home(HOME)
            .file("/home/u/.mozilla/firefox/profiles.ini", INI);
        if let Some(p) = prefs {
            sys = sys.file(&format!("{dir}/prefs.js"), p);
        }
        if let Some(u) = user {
            sys = sys.file(&format!("{dir}/user.js"), u);
        }
        sys
    }

    #[test]
    fn lists_profiles() {
        let ini = "[Profile0]\nPath=a\n[Profile1]\nIsRelative=0\nPath=/abs/b\n[Profile2]\nPath=\n[Install1]\nPath=x\n[General]\nPath=y\n";
        assert_eq!(
            profiles(Path::new("/r"), ini),
            [PathBuf::from("/r/a"), PathBuf::from("/abs/b")]
        );
        assert_eq!(profiles(Path::new("/r"), ""), Vec::<PathBuf>::new());
    }

    #[test]
    fn reads_the_pref() {
        assert_eq!(pref_value(OFF).as_deref(), Some("false"));
        let text = "user_pref(\"other\", true);\n  user_pref( \"ui.key.menuAccessKeyFocuses\" ,true ) ;\n// user_pref(\"ui.key.menuAccessKeyFocuses\", false);\n";
        assert_eq!(pref_value(text).as_deref(), Some("true"));
        assert_eq!(
            pref_value("user_pref(\"ui.key.menuAccessKeyFocusesX\", false);"),
            None
        );
        assert_eq!(
            pref_value("pref(\"ui.key.menuAccessKeyFocuses\", false);"),
            None
        );
        assert_eq!(
            pref_value("user_pref(\"ui.key.menuAccessKeyFocuses\", false"),
            None
        );
        assert_eq!(pref_value(""), None);
    }

    #[test]
    fn no_profile_passes() {
        assert_eq!(check(&Fake::new()).status, Status::Pass);
        let f = check(&Fake::new().home(HOME));
        assert_eq!(
            (f.status, f.reason.as_str()),
            (Status::Pass, "no Firefox profile found")
        );
    }

    #[test]
    fn false_in_prefs_or_user_js_passes() {
        let f = check(&one_profile(Some(OFF), None));
        assert_eq!(f.status, Status::Pass, "{f:?}");
        assert!(f.reason.ends_with("(1)"));
        assert_eq!(check(&one_profile(None, Some(OFF))).status, Status::Pass);
    }

    #[test]
    fn unset_or_true_warns_and_names_the_profile() {
        let f = check(&one_profile(None, None));
        assert_eq!(f.status, Status::Warn);
        assert!(f.reason.contains("/home/u/.mozilla/firefox/abc.default"));
        assert!(f.fix.unwrap().contains("about:config"));
        let on = OFF.replace("false", "true");
        assert_eq!(check(&one_profile(Some(&on), None)).status, Status::Warn);
    }

    #[test]
    fn user_js_wins_over_prefs_js() {
        let on = OFF.replace("false", "true");
        assert_eq!(
            check(&one_profile(Some(OFF), Some(&on))).status,
            Status::Warn
        );
        assert_eq!(
            check(&one_profile(Some(&on), Some(OFF))).status,
            Status::Pass
        );
        // A user.js that does not mention the pref leaves prefs.js in charge.
        assert_eq!(
            check(&one_profile(Some(OFF), Some("// x\n"))).status,
            Status::Pass
        );
    }

    #[test]
    fn snap_and_other_roots_are_searched() {
        let sys = Fake::new()
            .home(HOME)
            .file(
                "/home/u/snap/firefox/common/.mozilla/firefox/profiles.ini",
                INI,
            )
            .file(
                "/home/u/.config/mozilla/firefox/profiles.ini",
                "[Profile0]\nPath=p\n",
            )
            .file("/home/u/.config/mozilla/firefox/p/prefs.js", OFF);
        let f = check(&sys);
        assert_eq!(f.status, Status::Warn);
        assert!(
            f.reason
                .contains("snap/firefox/common/.mozilla/firefox/abc.default")
        );
        assert!(!f.reason.contains("/p,") && !f.reason.ends_with("/p"));
    }
}
