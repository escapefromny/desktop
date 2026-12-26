//! What removal keeps does not bring the Mac keys back (M1-01, MR-14).
//! Uninstall and --without-keys keep a udev rule or hid_apple options file
//! someone changed; such a file is not "installed", so a later plain
//! install leaves the keys out and the file as it is. The same files, byte
//! for byte cabbie's, still count, and removal still removes them. Nothing
//! here touches the machine (see support/mod.rs).

mod support;

use std::fs;

use support::*;

const LEFT_OUT: &str = "# Mac keys: not installed, and left out (--with-keys adds them)\n";
const UPGRADED: &str = "# Mac keys: installed, so upgraded (--without-keys removes them)\n";

/// The two files removal keeps when changed, each with a change and the
/// installer's own copy.
const CHANGED: [(&str, &str, &str); 2] = [
    (RULE, "# edited\n", "70-cabbie-input.rules"),
    (MODPROBE, "options hid_apple fnmode=2\n", "hid-apple.conf"),
];

/// The two ways to remove the keys part.
const REMOVALS: [&[&str]; 2] = [&["uninstall"], &["install", "--without-keys"]];

/// Every staged file of the keys part but `kept`.
fn other_keys_files(kept: &str) -> Vec<String> {
    [
        CABBIE_EXE,
        CABBIE_UNIT,
        RULE,
        MODULES,
        MODPROBE,
        "/usr/share/escapefromny/keys",
    ]
    .into_iter()
    .filter(|p| *p != kept)
    .map(String::from)
    .collect()
}

#[test]
fn a_changed_file_removal_kept_leaves_the_keys_out_of_a_plain_install() {
    for shell in SHELLS {
        for (path, text, _) in CHANGED {
            for removal in REMOVALS {
                let what = format!("{shell} {path} {removal:?}");
                let s = Scratch::new(&format!("kept-{shell}"));
                ok(&s.stage_in(shell, &["install", "--with-keys"]));
                write(&s.staged(path), text);
                let out = ok(&s.stage_in(shell, removal));
                assert!(
                    out.contains(&format!("kept: {} differs", s.sys(path))),
                    "{what}\n{out}"
                );
                fs::remove_file(s.dir.join("build.log")).unwrap();

                let out = ok(&s.stage_in(shell, &["install"]));
                assert!(out.contains(LEFT_OUT), "{what}\n{out}");
                assert_eq!(read(&s.staged(path)), text, "{what}");
                for other in other_keys_files(path) {
                    assert!(!s.staged(&other).exists(), "{what}: {other}");
                }
                assert!(!s.staged(QUIRKS).exists(), "{what}");
                assert!(!s.builds().contains("-p cabbie"), "{what}\n{}", s.builds());
                assert!(s.staged(SNAKE_EXE).is_file(), "{what}");

                // And again: the kept file still does not count.
                let out = ok(&s.stage_in(shell, &["install"]));
                assert!(out.contains(LEFT_OUT), "{what}\n{out}");
                let out = ok(&s.stage_in(shell, &["uninstall"]));
                assert!(out.contains("# Mac keys: not installed\n"), "{what}\n{out}");
                assert_eq!(read(&s.staged(path)), text, "{what}");
            }
        }
    }
}

#[test]
fn live_a_changed_file_alone_runs_nothing_of_cabbies() {
    for shell in SHELLS {
        for (path, text, _) in CHANGED {
            let s = Scratch::new(&format!("kept-live-{shell}"));
            write(&s.live_path(FNMODE), "3\n");
            write(&s.live_path(path), text);
            let out = ok(&s.live_in(shell, &["install"]));
            assert!(out.contains(LEFT_OUT), "{shell} {path}\n{out}");
            let calls = s.calls();
            for step in ["cabbie", "udevadm", "modprobe", "sudo sh -c", "initramfs"] {
                assert!(!calls.contains(step), "{shell} {path}: {step}\n{calls}");
            }
            assert!(!calls.contains(" set "), "{shell} {path}\n{calls}");
            assert_eq!(read(&s.live_path(path)), text);
            assert_eq!(read(&s.live_path(FNMODE)), "3\n");
        }
    }
}

#[test]
fn cabbies_own_file_alone_still_counts_and_is_removed() {
    for shell in SHELLS {
        for (path, _, asset_name) in CHANGED {
            let what = format!("{shell} {path}");
            let s = Scratch::new(&format!("kept-ours-{shell}"));
            write(&s.staged(path), &asset(asset_name));
            let out = ok(&s.stage_in(shell, &["install"]));
            assert!(out.contains(UPGRADED), "{what}\n{out}");
            assert!(s.staged(CABBIE_EXE).is_file(), "{what}");

            for removal in REMOVALS {
                let s = Scratch::new(&format!("kept-ours-rm-{shell}"));
                write(&s.staged(path), &asset(asset_name));
                let out = ok(&s.stage_in(shell, removal));
                let said = if removal[0] == "uninstall" {
                    "# Mac keys: installed, so removed too\n"
                } else {
                    "# Mac keys: remove the earlier install (--without-keys)\n"
                };
                assert!(out.contains(said), "{what} {removal:?}\n{out}");
                assert!(!s.staged(path).exists(), "{what} {removal:?}");
            }
        }
    }
}

#[test]
fn a_changed_file_beside_the_rest_of_the_keys_still_upgrades_them() {
    // Only a changed file on its own is left out: with cabbie's binary
    // there, the keys are installed and the plain install upgrades them,
    // replacing the file with cabbie's name, as --with-keys does.
    for (path, text, asset_name) in CHANGED {
        let s = Scratch::new("kept-beside");
        ok(&s.stage(&["install", "--with-keys"]));
        write(&s.staged(path), text);
        let out = ok(&s.stage(&["install"]));
        assert!(out.contains(UPGRADED), "{path}\n{out}");
        assert_eq!(read(&s.staged(path)), asset(asset_name), "{path}");
    }
}
