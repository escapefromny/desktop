//! The app's name, as the menu bar shows it (B1-15): the `names.json`
//! override (the user's, then the shipped one), else the Name of the app's
//! `.desktop` file localized as GLib reads it (what GNOME Shell's
//! `Shell.App.get_name()` returns, and so the extension's placeholder),
//! else a name made from the app id.
//!
//! The desktop file is the one GNOME Shell finds for the app id: GLib's
//! desktop-id lookup over the XDG data directories (a flatpak's exports are
//! there when flatpak's environment generator put them in
//! `XDG_DATA_DIRS`, for the shell and snake alike), the id tried as given
//! and as the shell canonicalizes a window class. GLib's checks that
//! TryExec and Exec name programs on `PATH` are not made: snake's `PATH`
//! is not the shell's, and a wrong refusal would lose the name.

mod desktop;
mod keyfile;
mod language;
mod mo;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::config::curated::{find_display_name, MenuDirs};
use crate::model::normalize_app_name;

pub(crate) use language::LocaleVars;

/// Where and in which languages the `.desktop` name is read.
#[derive(Clone, Debug, Default)]
pub(crate) struct NameEnv {
    /// The `applications` directories, in GLib's order.
    pub(crate) app_dirs: Vec<PathBuf>,
    /// `g_get_language_names`, for `Name[lang]`.
    pub(crate) languages: Vec<String>,
    /// gettext's catalog names for the messages locale, for a Name that is
    /// translated through a gettext domain.
    pub(crate) gettext_languages: Vec<String>,
    /// gettext's catalog directories.
    pub(crate) locale_dirs: Vec<PathBuf>,
}

impl NameEnv {
    /// The environment for `vars` (locale aliases from `alias_file`) over
    /// the XDG data directories `data_dirs`.
    pub(crate) fn new(
        data_dirs: &[PathBuf],
        vars: &LocaleVars,
        alias_file: &Path,
        locale_dirs: Vec<PathBuf>,
    ) -> Self {
        let aliases = language::read_aliases(alias_file);
        NameEnv {
            app_dirs: crate::harvest::desktop::application_dirs(data_dirs),
            languages: language::glib_language_names(vars, &aliases),
            gettext_languages: language::gettext_languages(vars, &aliases),
            locale_dirs,
        }
    }

    /// The process's environment, read once: snake's environment does not
    /// change while it runs.
    pub(crate) fn process() -> &'static NameEnv {
        static ENV: OnceLock<NameEnv> = OnceLock::new();
        ENV.get_or_init(|| {
            let locale_dirs = mo::LOCALE_DIRS.map(PathBuf::from).to_vec();
            NameEnv::new(
                &crate::harvest::xdg_data_dirs(),
                &LocaleVars::from_env(),
                Path::new(language::ALIAS_FILE),
                locale_dirs,
            )
        })
    }
}

/// The name of the app with id `app_id` in `env`.
pub(crate) fn app_name_in(app_id: &str, dirs: &MenuDirs, env: &NameEnv) -> String {
    find_display_name(app_id, dirs)
        .or_else(|| desktop::find(app_id, env).flatten())
        .unwrap_or_else(|| normalize_app_name(app_id))
}

/// The name of the app with id `app_id`, for the menu bar.
pub(crate) fn app_name(app_id: &str, dirs: &MenuDirs) -> String {
    app_name_in(app_id, dirs, NameEnv::process())
}

/// The name of the app whose desktop file is `path` (the harvest dump's
/// query), by the same rules: `names.json` for `app_id`, else the file's
/// localized Name unless GLib would refuse or hide it, else from the id.
pub(crate) fn app_name_of_file(
    app_id: &str,
    path: &Path,
    dirs: &MenuDirs,
    env: &NameEnv,
) -> String {
    let from_file = || match desktop::load(path, env) {
        desktop::Entry::App(name) => name,
        _ => None,
    };
    find_display_name(app_id, dirs)
        .or_else(from_file)
        .unwrap_or_else(|| normalize_app_name(app_id))
}
