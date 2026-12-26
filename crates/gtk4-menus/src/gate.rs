//! The load-time gate (condition C-c): the first thing `g_io_module_load`
//! does, before any dlsym, hook or GLib/GObject type lookup. It decides from
//! the environment, one `stat` and `/proc/self` alone whether the module may
//! do anything at all in this process. Pure Rust; no GLib call.
//!
//! Order: the kill switch (`EFNY_GTK4_MENUS=0`, then the file
//! `$XDG_CONFIG_HOME/escapefromny/gtk4-menus.disabled`), then the process
//! identity (`/proc/self/exe`, `/proc/self/cmdline`) against the denylist of
//! session daemons. An identity that cannot be read denies (safe default).
#![deny(unsafe_code)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Who this process is, as `/proc/self` tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identity {
    /// Target of `/proc/self/exe`.
    pub(crate) exe: PathBuf,
    /// `/proc/self/cmdline`, split at NUL.
    pub(crate) argv: Vec<String>,
}

/// What the gate decided. Everything but `Run` means: do nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Decision {
    Run,
    /// `EFNY_GTK4_MENUS=0`.
    KillSwitchEnv,
    /// The kill-switch file exists.
    KillSwitchFile(PathBuf),
    /// A session daemon: the denylist rule and the name it matched.
    Denied {
        rule: &'static str,
        name: String,
    },
    /// `/proc/self/exe` or `/proc/self/cmdline` could not be read.
    NoIdentity,
}

/// Name prefixes (of the executable or of argv[0], basename) of processes
/// the module never touches: the shell and its helpers, the settings
/// daemons, portals, the session's other services. Most of them are not
/// GtkApplications, so the module would stay inert anyway; this is the
/// defence in depth C-c asks for.
const DENY_PREFIXES: &[&str] = &[
    "gnome-shell", // gnome-shell, -calendar-server, -portal-helper
    "mutter",      // mutter-x11-frames
    "gsd-",
    "xdg-desktop-portal",
    "xdg-document-portal",
    "xdg-permission-store",
    "goa-", // goa-daemon, goa-identity-service
    "ibus",
    "gnome-session",
    "gdm",
    "at-spi",
    "evolution-",
    "gvfs",
    "dconf-service",
    "gnome-keyring",
    // gcr's session services; gcr-viewer and gcr-viewer-gtk4 are apps.
    "gcr-prompter",
    "gcr-ssh-",  // gcr-ssh-agent, gcr-ssh-askpass
    "gcr4-ssh-", // gcr4-ssh-askpass
    "tracker",
    "localsearch",
];

/// GJS hosts gnome-shell's own services (org.gnome.Shell.Notifications,
/// .Screencast, .Extensions, org.gnome.ScreenSaver) and extensions' helper
/// processes: a script under a `share/gnome-shell/` directory on the
/// command line. The Extensions app (`gnome-extensions-app`:
/// `gjs -m /usr/share/gnome-shell/org.gnome.Extensions`) lives there too
/// and is an ordinary GTK 4 app, so the services are matched by name.
const GJS_SHELL_MARK: &str = "/share/gnome-shell/";

/// What follows `GJS_SHELL_MARK` in a service's script path: a prefix, or
/// (`$` at the end) the whole rest.
const GJS_SHELL_SERVICES: &[&str] = &["org.gnome.Shell.", "org.gnome.ScreenSaver$", "extensions/"];

/// Whether a command-line argument is the script of a gnome-shell service.
fn is_shell_service_script(arg: &str) -> bool {
    let Some((_, rest)) = arg.split_once(GJS_SHELL_MARK) else {
        return false;
    };
    GJS_SHELL_SERVICES
        .iter()
        .any(|s| match s.strip_suffix('$') {
            Some(whole) => rest == whole,
            None => rest.starts_with(s),
        })
}

/// The environment variable of the kill switch, and the value that
/// disables the module.
pub(crate) const KILL_ENV: &str = "EFNY_GTK4_MENUS";

/// The kill-switch file, if a config directory can be determined:
/// `$XDG_CONFIG_HOME` when it is set and absolute (the XDG base directory
/// rule), else `$HOME/.config`.
pub(crate) fn kill_file(
    xdg_config_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    let config = match xdg_config_home.map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => dir,
        _ => {
            let home = PathBuf::from(home?);
            if !home.is_absolute() {
                return None;
            }
            home.join(".config")
        }
    };
    Some(config.join("escapefromny").join("gtk4-menus.disabled"))
}

/// The gate. `env` reads an environment variable, `exists` stats a path,
/// `identity` is `None` when `/proc/self` could not be read.
pub(crate) fn decide(
    env: &dyn Fn(&str) -> Option<OsString>,
    exists: &dyn Fn(&Path) -> bool,
    identity: Option<&Identity>,
) -> Decision {
    if env(KILL_ENV).is_some_and(|v| v == "0") {
        return Decision::KillSwitchEnv;
    }
    if let Some(file) = kill_file(env("XDG_CONFIG_HOME"), env("HOME"))
        && exists(&file)
    {
        return Decision::KillSwitchFile(file);
    }
    let Some(id) = identity else {
        return Decision::NoIdentity;
    };
    match denied(id) {
        Some((rule, name)) => Decision::Denied { rule, name },
        None => Decision::Run,
    }
}

/// The denylist rule `id` matches, with the name that matched.
fn denied(id: &Identity) -> Option<(&'static str, String)> {
    let exe = basename(&id.exe.to_string_lossy());
    let argv0 = id.argv.first().map(|a| basename(a)).unwrap_or_default();
    for name in [exe.as_str(), argv0.as_str()] {
        if let Some(prefix) = DENY_PREFIXES.iter().find(|p| name.starts_with(**p)) {
            return Some((prefix, name.to_string()));
        }
    }
    let gjs = exe.starts_with("gjs") || argv0.starts_with("gjs");
    if gjs && id.argv.iter().skip(1).any(|a| is_shell_service_script(a)) {
        return Some(("gjs shell service", exe));
    }
    None
}

/// The last path component, without the " (deleted)" the kernel appends to
/// `/proc/self/exe` of a replaced binary.
fn basename(path: &str) -> String {
    let path = path.strip_suffix(" (deleted)").unwrap_or(path);
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// Reads this process's identity from `/proc/self`.
pub(crate) fn read_identity() -> Option<Identity> {
    identity_from(Path::new("/proc/self"))
}

/// The identity under a procfs-like `dir` (`exe` link, `cmdline` file).
/// `None` if either cannot be read or the command line is empty.
pub(crate) fn identity_from(dir: &Path) -> Option<Identity> {
    let exe = std::fs::read_link(dir.join("exe")).ok()?;
    let raw = std::fs::read(dir.join("cmdline")).ok()?;
    let argv = parse_cmdline(&raw);
    if argv.is_empty() {
        return None;
    }
    Some(Identity { exe, argv })
}

/// `/proc/<pid>/cmdline`: NUL-separated, NUL-terminated arguments.
pub(crate) fn parse_cmdline(raw: &[u8]) -> Vec<String> {
    if raw.is_empty() {
        return Vec::new();
    }
    let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
    raw.split(|b| *b == 0)
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect()
}

#[cfg(test)]
#[path = "gate_tests/mod.rs"]
mod tests;
