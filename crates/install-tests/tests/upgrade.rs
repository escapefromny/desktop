//! Installing over today's separate installs (support/old.rs, as on
//! devpc): everything is replaced in place, nothing stale is left, the
//! keys are kept unless --without-keys, and uninstall removes all of it.
//! Nothing here touches the machine (see support/mod.rs).

mod support;

use std::path::Path;

use cabbie_config::SHIPPED_ROOT;
use support::old::{STALE, THEIR_QUIRKS};
use support::repo::{ACCELS, BORDERS, KEYS, MENUS};
use support::*;

fn share(s: &Scratch, name: &str) -> std::path::PathBuf {
    s.staged(&format!("{SHARE}/{name}"))
}

/// Everything of the new install is in place under DESTDIR.
fn upgraded(s: &Scratch, keys: bool, what: &str) {
    assert_eq!(
        read(&s.staged(SNAKE_EXE)),
        stubs::snake_bin("built"),
        "{what}"
    );
    assert_eq!(
        read(&s.staged(SNAKE_UNIT)),
        asset("snake.service"),
        "{what}"
    );
    assert_eq!(
        read(&s.staged(EFNY_DOCK_EXE)),
        stubs::dock_bin("built"),
        "{what}"
    );
    assert_eq!(
        read(&s.staged(EFNY_MENUBAR_EXE)),
        stubs::menubar_bin("built"),
        "{what}"
    );
    assert_eq!(
        read(&s.staged(EFNY_SETTINGS_EXE)),
        stubs::settings_bin("built"),
        "{what}"
    );
    assert_eq!(
        read(&s.staged(SETTINGS_DESKTOP)),
        asset("org.escapefromny.Settings.desktop"),
        "{what}"
    );
    assert_eq!(tree_files(&share(s, "menus")), pairs(&MENUS), "{what}");
    assert_eq!(tree_files(&share(s, "accels")), pairs(&ACCELS), "{what}");
    assert_eq!(tree_files(&share(s, "borders")), pairs(&BORDERS), "{what}");
    for path in STALE {
        assert!(!s.staged(path).exists(), "{what}: {path} lingers");
    }
    let ext = s.staged_ext();
    assert!(!ext.join("stale.js").exists(), "{what}");
    assert!(
        read(&ext.join("metadata.json")).contains("\"version-name\": \"0.2.0\""),
        "{what}"
    );
    assert!(ext.join("schemas/gschemas.compiled").is_file(), "{what}");
    let keys_tree = s.staged(SHIPPED_ROOT);
    if keys {
        assert_eq!(
            read(&s.staged(CABBIE_EXE)),
            stubs::cabbie_bin(s, "built", 0),
            "{what}"
        );
        assert_eq!(
            read(&s.staged(CABBIE_UNIT)),
            asset("cabbie.service"),
            "{what}"
        );
        assert_eq!(tree_files(&keys_tree), pairs(&KEYS), "{what}");
        assert_eq!(
            read(&s.staged(QUIRKS)),
            format!("{THEIR_QUIRKS}\n{}", quirk_block()),
            "{what}"
        );
        assert_eq!(
            names(&s.staged(SHARE)),
            ["accels", "borders", "keys", "menus"],
            "{what}"
        );
    } else {
        for path in [CABBIE_EXE, CABBIE_UNIT, RULE, MODULES, MODPROBE] {
            assert!(!s.staged(path).exists(), "{what}: {path}");
        }
        assert!(!keys_tree.exists(), "{what}");
        assert_eq!(
            names(&s.staged(SHARE)),
            ["accels", "borders", "menus"],
            "{what}"
        );
    }
}

#[test]
fn installing_over_the_old_layout_upgrades_every_part_in_place() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("up-{shell}"));
        s.old_install(true, true);
        let out = ok(&s.stage_in(shell, &["install"]));
        assert!(
            out.contains("# Mac keys: installed, so upgraded (--without-keys removes them)\n"),
            "{out}"
        );
        upgraded(&s, true, shell);
    }
}

#[test]
fn an_old_layout_without_the_keys_stays_without_them() {
    let s = Scratch::new("up-nokeys");
    s.old_install(true, false);
    ok(&s.stage(&["install"]));
    upgraded(&s, false, "no keys");
}

#[test]
fn without_keys_over_the_old_layout_removes_them_and_upgrades_the_rest() {
    let s = Scratch::new("up-without");
    s.old_install(true, true);
    ok(&s.stage(&["install", "--without-keys"]));
    upgraded(&s, false, "--without-keys");
    assert_eq!(read(&s.staged(QUIRKS)), THEIR_QUIRKS);
}

#[test]
fn a_live_upgrade_replaces_the_extension_and_restarts_snake_and_cabbie() {
    let s = Scratch::new("up-live");
    s.old_install(false, true);
    ok(&s.live(&["install"]));
    let calls = s.calls();
    assert!(!calls.contains("stop"), "an upgrade stops nothing\n{calls}");
    for unit in ["snake", "cabbie"] {
        assert_eq!(
            calls
                .matches(&format!("systemctl --user try-restart {unit}.service\n"))
                .count(),
            1,
            "{unit}\n{calls}"
        );
    }
    assert!(!calls.contains("--user restart"), "{calls}");
    for name in ["menus", "accels", "keys"] {
        assert!(
            calls.contains(&format!(
                "sudo mv {0}/{name} {0}/.{name}.old\n",
                s.sys(SHARE)
            )),
            "{name}: the old tree is set aside\n{calls}"
        );
    }
    let ext = Path::new(&s.ext()).to_owned();
    assert!(!ext.join("stale.js").exists());
    assert!(ext.join("extension.js").is_file());
}

#[test]
fn uninstall_over_the_old_layout_removes_every_part() {
    let s = Scratch::new("up-uninstall");
    s.old_install(true, true);
    ok(&s.stage(&["uninstall"]));
    let left: Vec<String> = tree_files(&s.staged(""))
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert_eq!(left, [QUIRKS.trim_start_matches('/')]);
    assert_eq!(read(&s.staged(QUIRKS)), THEIR_QUIRKS);
    assert!(!s.staged_ext().exists());
}
