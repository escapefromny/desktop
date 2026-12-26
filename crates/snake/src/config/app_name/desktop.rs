//! The app's `.desktop` file as GNOME Shell finds it for an app id, and
//! its Name as `GDesktopAppInfo` reads it.

use std::path::Path;

use super::keyfile::KeyFile;
use super::{mo, NameEnv};
use crate::harvest::desktop::find_in_dir;

const GROUP: &str = "Desktop Entry";

/// What GLib makes of one desktop file.
#[derive(Debug, PartialEq)]
pub(crate) enum Entry {
    /// Not an app GLib loads (unparsable, first group not `[Desktop
    /// Entry]`, Type not `Application`): the lookup goes on to the next
    /// directory.
    Refused,
    /// `Hidden=true`: GLib finds no app for the id.
    Hidden,
    /// An app, with its localized Name if it has a non-empty one.
    App(Option<String>),
}

/// Loads a desktop file as `g_desktop_app_info_new_from_filename` does
/// (TryExec and Exec are not checked; see the module docs) and reads its
/// Name localized for `env`.
pub(crate) fn load(path: &Path, env: &NameEnv) -> Entry {
    let Some(kf) = std::fs::read(path)
        .ok()
        .and_then(|data| KeyFile::parse(&data))
    else {
        return Entry::Refused;
    };
    if kf.start_group() != GROUP || kf.string(GROUP, "Type").as_deref() != Some("Application") {
        return Entry::Refused;
    }
    if kf.boolean(GROUP, "Hidden") {
        return Entry::Hidden;
    }
    // Ubuntu's GLib translates an untranslated Name through gettext with
    // the file's domain: X-GNOME-Gettext-Domain when present, else
    // X-Ubuntu-Gettext-Domain.
    let domain = kf
        .string(GROUP, "X-GNOME-Gettext-Domain")
        .or_else(|| kf.string(GROUP, "X-Ubuntu-Gettext-Domain"));
    let gettext = |msgid: &str| {
        let domain = domain.as_deref().filter(|_| !msgid.is_empty())?;
        mo::translate(
            msgid,
            &mo::catalogs(domain, &env.gettext_languages, &env.locale_dirs),
        )
    };
    let name = kf.locale_string(GROUP, "Name", &env.languages, gettext);
    Entry::App(name.filter(|n| !n.is_empty()))
}

/// `g_desktop_app_info_new(id.desktop)`: the first directory holding a
/// file for the id that GLib loads decides. None when no directory does,
/// or the deciding file is Hidden.
fn desktop_app(id: &str, env: &NameEnv) -> Option<Option<String>> {
    for dir in &env.app_dirs {
        let Some(path) = find_in_dir(dir, id) else {
            continue;
        };
        match load(&path, env) {
            Entry::Refused => continue,
            Entry::Hidden => return None,
            Entry::App(name) => return Some(name),
        }
    }
    None
}

/// The ids GNOME Shell tries for a window's class
/// (`shell_app_system_lookup_desktop_wmclass`): the class as given, then
/// lowercased with spaces made dashes, each also behind the vendor
/// prefixes `gnome-`, `fedora-`, `mozilla-` and `debian-`.
pub(crate) fn candidate_ids(app_id: &str) -> Vec<String> {
    let canonical = app_id.to_ascii_lowercase().replace(' ', "-");
    let mut ids = Vec::new();
    let bases = if canonical == app_id {
        vec![canonical]
    } else {
        vec![app_id.to_string(), canonical]
    };
    for base in bases {
        ids.push(base.clone());
        ids.extend(["gnome-", "fedora-", "mozilla-", "debian-"].map(|p| format!("{p}{base}")));
    }
    ids
}

/// The Name of the app the shell finds for `app_id`: Some(None) when it
/// finds an app with no usable Name, None when it finds no app.
pub(crate) fn find(app_id: &str, env: &NameEnv) -> Option<Option<String>> {
    candidate_ids(app_id)
        .iter()
        .find_map(|id| desktop_app(id, env))
}
