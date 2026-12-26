//! The GTK 4 menus env file's write (RB-8): written next to itself and
//! moved in, so a failed write or move leaves the file as it was and no
//! `.new` beside it. Nothing here touches the machine (see
//! support/mod.rs).

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use support::*;

/// A stub `mv` that fails for the env file and is the real one otherwise
/// (the data and the extension are moved into place too).
const MV_FAILS_FOR_THE_ENV_FILE: &str = "#!/bin/sh\n\
    case \"$*\" in *60-escapefromny-gtk4-menus.conf.new*) echo 'mv: stub failure' >&2; exit 1 ;; esac\n\
    exec /usr/bin/mv \"$@\"\n";

/// An install with the option whose env file is then the plain line of
/// an earlier install, so an upgrade that got through would change it.
fn installed_with_the_plain_line(shell: &str, tag: &str) -> Scratch {
    let s = Scratch::new(&format!("{tag}-{shell}"));
    ok(&s.stage_in(shell, &["install", "--with-gtk4-menus"]));
    write(&s.staged_gtk4_env(), &s.gtk4_conf_plain());
    s
}

fn env_dir(s: &Scratch) -> std::path::PathBuf {
    s.staged_gtk4_env().parent().unwrap().to_owned()
}

#[test]
fn a_failed_move_leaves_the_env_file_as_it_was_and_no_new_file() {
    for shell in SHELLS {
        // An upgrade: the earlier file stays, byte for byte.
        let s = installed_with_the_plain_line(shell, "gtk4-mv-up");
        s.stub("mv", MV_FAILS_FOR_THE_ENV_FILE);
        let out = s.stage_in(shell, &["install"]);
        refused(
            &out,
            1,
            &format!(
                "error: moving {}.new into place failed; {} was left as it was\n",
                s.staged_gtk4_env().display(),
                s.gtk4_env()
            ),
        );
        assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf_plain(), "{shell}");
        assert_eq!(
            names(&env_dir(&s)),
            ["60-escapefromny-gtk4-menus.conf"],
            "{shell}: no .new left"
        );
        assert!(s.builds_left().is_empty(), "{shell}");

        // A first install: still no env file, and no .new.
        let s = Scratch::new(&format!("gtk4-mv-new-{shell}"));
        s.stub("mv", MV_FAILS_FOR_THE_ENV_FILE);
        let out = s.stage_in(shell, &["install", "--with-gtk4-menus"]);
        refused(&out, 1, "into place failed");
        assert!(names(&env_dir(&s)).is_empty(), "{shell}");
    }
}

/// Makes `dir` read-only for the test's duration, and writable again on
/// drop so the scratch can be removed.
struct ReadOnly<'a>(&'a Path);

impl<'a> ReadOnly<'a> {
    fn new(dir: &'a Path) -> Self {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).unwrap();
        // The test needs the write to fail; as root it would not.
        let probe = dir.join("probe");
        assert!(
            fs::write(&probe, "").is_err(),
            "{} is still writable (running as root?): this test cannot make the write fail",
            dir.display()
        );
        ReadOnly(dir)
    }
}

impl Drop for ReadOnly<'_> {
    fn drop(&mut self) {
        let _ = fs::set_permissions(self.0, fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn a_failed_write_never_touches_the_env_file() {
    for shell in SHELLS {
        let s = installed_with_the_plain_line(shell, "gtk4-ro");
        let dir = env_dir(&s);
        // The file itself stays writable: only a write next to it fails,
        // so a write straight into it would get through and show.
        assert_eq!(mode(&s.staged_gtk4_env()), 0o644);
        let out = {
            let _ro = ReadOnly::new(&dir);
            s.stage_in(shell, &["install"])
        };
        refused(
            &out,
            1,
            &format!(
                "error: writing {}.new failed; {} was left as it was\n",
                s.staged_gtk4_env().display(),
                s.gtk4_env()
            ),
        );
        assert_eq!(read(&s.staged_gtk4_env()), s.gtk4_conf_plain(), "{shell}");
        assert_eq!(
            names(&dir),
            ["60-escapefromny-gtk4-menus.conf"],
            "{shell}: no .new left"
        );
        assert!(s.builds_left().is_empty(), "{shell}");
    }
}
