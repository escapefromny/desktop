//! The running cabbie's desktop: keymaps gated on `desktop` or
//! `desktop_version` (the shipped GNOME and KDE ones among them) apply only
//! when `cabbie serve` detected the desktop at startup, from
//! `XDG_CURRENT_DESKTOP`, `XDG_SESSION_DESKTOP` or `DESKTOP_SESSION` in its
//! own environment. Read with a `Status()` call, which changes nothing.

use cabbie_core::env::DESKTOP_VARS;
use cabbie_dbus::Status;

use crate::doctor::INSTALL;
use crate::doctor::UNIT;
use crate::doctor::report::Finding;
use crate::doctor::system::System;

const NAME: &str = "desktop";

/// What an empty desktop, distro or version shows as.
const UNKNOWN: &str = "unknown";

fn or_unknown(name: &str) -> &str {
    if name.is_empty() { UNKNOWN } else { name }
}

pub fn check(sys: &dyn System) -> Finding {
    let session = sys.env("XDG_SESSION_TYPE").unwrap_or_default();
    match session.as_str() {
        "wayland" | "x11" => {}
        "" => {
            return Finding::warn(
                NAME,
                "cannot tell whether this is a graphical session: XDG_SESSION_TYPE is not set",
                "run doctor inside the desktop session",
            );
        }
        other => {
            return Finding::pass(
                NAME,
                format!("not a graphical session (XDG_SESSION_TYPE={other}): no desktop to detect"),
            );
        }
    }
    let dict = match sys.daemon_status() {
        Ok(Some(dict)) => dict,
        Ok(None) => {
            return Finding::warn(
                NAME,
                "cabbie is not running, so the desktop it detected cannot be checked",
                format!("`systemctl --user start {UNIT}`, then run doctor again"),
            );
        }
        Err(e) => {
            return Finding::warn(
                NAME,
                format!("cannot ask the running cabbie: {e}"),
                "run doctor inside the desktop session",
            );
        }
    };
    let status = match Status::from_dict(&dict) {
        Ok(status) => status,
        Err(e) => {
            return Finding::warn(
                NAME,
                format!("cannot read the running cabbie's Status() reply: {e}"),
                format!("install this version ({INSTALL}) and `systemctl --user restart {UNIT}`"),
            );
        }
    };
    let e = &status.engine;
    if !dict.contains_key("desktop") {
        return Finding::fail(
            NAME,
            format!(
                "the running cabbie ({}) is older than desktop detection, so keymaps for a \
                 desktop (`when.desktop`, `desktop_version`) never apply",
                status.version
            ),
            format!("install this version ({INSTALL}) and `systemctl --user restart {UNIT}`"),
        );
    }
    if e.desktop.is_empty() {
        let here = match sys.env(DESKTOP_VARS[0]) {
            Some(v) if !v.trim().is_empty() => format!(" (this shell has {}={v})", DESKTOP_VARS[0]),
            _ => String::new(),
        };
        return Finding::fail(
            NAME,
            format!(
                "the running cabbie detected no desktop: it was started without {} in its \
                 environment{here}, so keymaps for a desktop (`when.desktop`, \
                 `desktop_version`) never apply",
                DESKTOP_VARS.join(", ")
            ),
            format!(
                "the session must export XDG_CURRENT_DESKTOP to the systemd user manager \
                 (`systemctl --user import-environment XDG_CURRENT_DESKTOP`), then \
                 `systemctl --user restart {UNIT}`"
            ),
        );
    }
    let version = e
        .desktop_version
        .map_or_else(|| UNKNOWN.to_owned(), |v| v.to_string());
    Finding::pass(
        NAME,
        format!(
            "cabbie sees desktop {}, distro {}, desktop_version {version}",
            e.desktop,
            or_unknown(&e.distro)
        ),
    )
}

#[cfg(test)]
mod tests;
