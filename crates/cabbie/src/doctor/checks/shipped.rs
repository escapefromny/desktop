//! The shipped config tree (keys.md, Keymaps and modmaps): installed at
//! [`SHIPPED_ROOT`] with its four entries, and loading without errors.

use std::io;
use std::path::Path;

use cabbie_config::{GROUPS_FILE, KEYMAPS_DIR, MODMAPS_DIR, SETTINGS_FILE, SHIPPED_ROOT};

use super::names_with_suffix;
use crate::doctor::INSTALL;
use crate::doctor::report::Finding;
use crate::doctor::system::System;

const NAME: &str = "shipped keymaps";

fn install_fix() -> String {
    format!("{INSTALL} (installs the configs checkout's keys/ to {SHIPPED_ROOT})")
}

/// The entries of a shipped tree that are missing, in tree order.
fn missing(sys: &dyn System) -> Vec<String> {
    let root = Path::new(SHIPPED_ROOT);
    let mut out = Vec::new();
    for file in [SETTINGS_FILE, GROUPS_FILE] {
        if sys.read_file(&root.join(file)).is_err() {
            out.push(file.to_owned());
        }
    }
    for dir in [KEYMAPS_DIR, MODMAPS_DIR] {
        let path = root.join(dir).display().to_string();
        if names_with_suffix(sys, &path, ".toml").is_empty() {
            out.push(format!("{dir}/*.toml"));
        }
    }
    out
}

pub fn check(sys: &dyn System) -> Finding {
    let root = Path::new(SHIPPED_ROOT);
    match sys.list_dir(root) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Finding::fail(
                NAME,
                format!("{SHIPPED_ROOT} does not exist; cabbie runs with no keymaps"),
                install_fix(),
            );
        }
        Err(e) => {
            return Finding::fail(
                NAME,
                format!("cannot read {SHIPPED_ROOT}: {e}"),
                format!("make it readable, or reinstall with {}", install_fix()),
            );
        }
    }
    let missing = missing(sys);
    if !missing.is_empty() {
        return Finding::fail(
            NAME,
            format!("{SHIPPED_ROOT} has no {}", missing.join(", ")),
            install_fix(),
        );
    }
    match sys.load_tree(root) {
        Ok(loaded) => Finding::pass(
            NAME,
            format!(
                "{SHIPPED_ROOT} loads: {} keymaps, {} modmaps",
                loaded.keymaps, loaded.modmaps
            ),
        ),
        Err(reason) => Finding::fail(
            NAME,
            format!("{SHIPPED_ROOT} does not load: {reason}"),
            format!(
                "`cabbie check {SHIPPED_ROOT}` lists every error; reinstall with {}",
                install_fix()
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::fake::Fake;
    use crate::doctor::report::Status;
    use crate::doctor::system::Loaded;

    fn installed() -> Fake {
        Fake::new()
            .file(&format!("{SHIPPED_ROOT}/settings.toml"), "")
            .file(&format!("{SHIPPED_ROOT}/groups.toml"), "")
            .file(&format!("{SHIPPED_ROOT}/keymaps/10-a.toml"), "")
            .file(&format!("{SHIPPED_ROOT}/modmaps/10-b.toml"), "")
    }

    #[test]
    fn an_installed_tree_that_loads_passes_with_its_counts() {
        let sys = installed().tree(
            SHIPPED_ROOT,
            Ok(Loaded {
                keymaps: 40,
                modmaps: 6,
            }),
        );
        let f = check(&sys);
        assert_eq!(f.status, Status::Pass, "{f:?}");
        assert_eq!(
            f.reason,
            "/usr/share/escapefromny/keys loads: 40 keymaps, 6 modmaps"
        );
        assert_eq!(f.fix, None);
    }

    #[test]
    fn a_missing_tree_fails_with_the_install_fix() {
        let f = check(&Fake::new().dir("/usr/share/escapefromny"));
        assert_eq!(f.status, Status::Fail);
        assert_eq!(
            f.reason,
            "/usr/share/escapefromny/keys does not exist; cabbie runs with no keymaps"
        );
        assert_eq!(
            f.fix.as_deref(),
            Some(
                "`sh install/install.sh install --with-keys` (installs the configs checkout's keys/ to /usr/share/escapefromny/keys)"
            )
        );
    }

    #[test]
    fn a_partial_tree_names_what_is_missing() {
        let sys = Fake::new()
            .file(&format!("{SHIPPED_ROOT}/groups.toml"), "")
            .file(&format!("{SHIPPED_ROOT}/keymaps/README"), "")
            .file(&format!("{SHIPPED_ROOT}/modmaps/10-b.toml"), "");
        let f = check(&sys);
        assert_eq!(f.status, Status::Fail);
        assert_eq!(
            f.reason,
            "/usr/share/escapefromny/keys has no settings.toml, keymaps/*.toml"
        );

        let f = check(&Fake::new().dir(SHIPPED_ROOT));
        assert_eq!(
            f.reason,
            "/usr/share/escapefromny/keys has no settings.toml, groups.toml, keymaps/*.toml, modmaps/*.toml"
        );
    }

    #[test]
    fn a_tree_with_errors_fails_and_points_at_cabbie_check() {
        let sys = installed().tree(
            SHIPPED_ROOT,
            Err("2 errors, first settings.toml:2:16: bad".into()),
        );
        let f = check(&sys);
        assert_eq!(f.status, Status::Fail);
        assert_eq!(
            f.reason,
            "/usr/share/escapefromny/keys does not load: 2 errors, first settings.toml:2:16: bad"
        );
        assert!(
            f.fix
                .as_deref()
                .unwrap()
                .starts_with("`cabbie check /usr/share/escapefromny/keys` lists every error"),
            "{f:?}"
        );
    }

    #[test]
    fn an_unreadable_root_is_not_reported_as_missing() {
        let f = check(&installed().unreadable(SHIPPED_ROOT));
        assert_eq!(f.status, Status::Fail);
        assert!(
            f.reason
                .starts_with("cannot read /usr/share/escapefromny/keys: "),
            "{f:?}"
        );
    }
}
