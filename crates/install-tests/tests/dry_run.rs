//! --dry-run prints every command and changes nothing: under DESTDIR, and
//! "live" on a machine like devpc (today's separate installs, keys
//! included, hid_apple loaded, an initramfs holding it), whose whole
//! output is held to golden/devpc-dry-run.txt. Nothing here touches the
//! machine (see support/mod.rs).

mod support;

use std::fs;

use support::*;

#[test]
fn destdir_dry_runs_change_nothing() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("dry-{shell}"));
        s.old_install(true, true);
        let before = tree_files(&s.dest());
        for args in [
            &["install", "--dry-run"][..],
            &["install", "--with-keys", "--dry-run"],
            &["install", "--without-keys", "--dry-run"],
            &["uninstall", "--dry-run"],
        ] {
            let out = ok(&s.stage_in(shell, args));
            assert!(
                out.ends_with("dry run: nothing was changed.\n"),
                "{shell} {args:?}\n{out}"
            );
            assert!(!out.contains("\ninstalled"), "{out}");
            assert_eq!(tree_files(&s.dest()), before, "{shell} {args:?}");
            assert_eq!(s.calls(), "", "{shell} {args:?}");
            assert_eq!(s.builds(), "", "{shell} {args:?}");
            assert!(!s.home().join(".cache").exists(), "{shell} {args:?}");
        }
    }
}

/// A machine like devpc, on the scratch root.
fn devpc(s: &Scratch) {
    s.old_install(false, true);
    write(&s.live_path(FNMODE), "1\n");
    let release = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap();
    write(
        &s.live_path(&format!("/boot/initrd.img-{}", release.trim())),
        "",
    );
    s.stub_case(
        "lsinitramfs",
        "echo usr/lib/modules/7.0/kernel/drivers/hid/hid-apple.ko.zst\necho etc/modprobe.d/cabbie-hid-apple.conf",
    );
    s.set_gsetting("org.gnome.mutter", "overlay-key", "''");
    s.set_gsetting(
        "org.gnome.shell.keybindings",
        "toggle-overview",
        "['<Shift><Control>space']",
    );
}

/// The output with the scratch's paths, the run's temp file and the
/// kernel release made stable.
fn normalize(s: &Scratch, out: &str) -> String {
    let release = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap();
    let mut text = out.replace(&s.dir.display().to_string(), "<scratch>");
    text = text.replace(release.trim(), "<release>");
    text.lines()
        .map(|l| match l.find("<scratch>/tmp/tmp.") {
            Some(at) => {
                let end = l[at..].find(' ').map_or(l.len(), |e| at + e);
                format!("{}<scratch>/tmp/<quirks temp file>{}", &l[..at], &l[end..])
            }
            None => l.to_owned(),
        })
        .map(|l| l + "\n")
        .collect()
}

#[test]
fn a_dry_run_on_a_machine_like_slate_prints_every_step() {
    let s = Scratch::new("dry-devpc");
    devpc(&s);
    let before = tree_files(&s.dir.join("root"));
    let out = ok(&s.live(&["install", "--dry-run"]));
    let actual = normalize(&s, &out);
    let want = include_str!("golden/devpc-dry-run.txt");
    if actual != want {
        let path = std::env::temp_dir().join("efny-devpc-dry-run.actual");
        fs::write(&path, &actual).unwrap();
        panic!(
            "the dry run differs from golden/devpc-dry-run.txt; this run's is in {}",
            path.display()
        );
    }
    // It only read: the initramfs listing, and nothing that changes.
    assert_eq!(
        s.calls(),
        "lsinitramfs <initrd>\n".replace(
            "<initrd>",
            &s.sys(&format!(
                "/boot/initrd.img-{}",
                fs::read_to_string("/proc/sys/kernel/osrelease")
                    .unwrap()
                    .trim()
            ))
        )
    );
    assert_eq!(s.builds(), "");
    assert_eq!(tree_files(&s.dir.join("root")), before);
    assert!(std::path::Path::new(&s.ext()).join("stale.js").is_file());
}
