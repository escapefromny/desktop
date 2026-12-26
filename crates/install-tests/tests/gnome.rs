//! The two GNOME settings the keys part applies for the current user,
//! against a `gsettings` stub backed by one file per key. Nothing here
//! touches the live settings (see support/mod.rs). Resetting them when the
//! keys are removed is in gnome_reset.rs.

mod support;

use support::*;

const OVERLAY: &str = "gsettings set org.gnome.mutter overlay-key ''\n";
const OVERVIEW: &str =
    "gsettings set org.gnome.shell.keybindings toggle-overview ['<Shift><Control>space']\n";

fn settings_calls(s: &Scratch) -> String {
    s.calls()
        .lines()
        .filter(|l| l.starts_with("gsettings set org.gnome."))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn gnome_settings_apply_once_and_report() {
    for shell in SHELLS {
        let s = Scratch::new(&format!("gnome-{shell}"));
        let out = ok(&s.live_in(shell, &["install", "--with-keys"]));
        in_order(
            &out,
            &[
                "set: org.gnome.mutter overlay-key from 'Super_L' to ''\n",
                "set: org.gnome.shell.keybindings toggle-overview from ['<Super>s'] to ['<Shift><Control>space']\n",
            ],
        );
        assert_eq!(
            settings_calls(&s),
            format!("{OVERLAY}{OVERVIEW}"),
            "{shell}"
        );
        // (The sudo stub writes nothing, so the keys must be asked for again.)
        let again = ok(&s.live_in(shell, &["install", "--with-keys"]));
        in_order(
            &again,
            &[
                "unchanged: org.gnome.mutter overlay-key is ''\n",
                "unchanged: org.gnome.shell.keybindings toggle-overview is ['<Shift><Control>space']\n",
            ],
        );
        assert_eq!(
            settings_calls(&s).lines().count(),
            2,
            "{shell}: nothing set again"
        );
    }
}

#[test]
fn gnome_settings_in_a_dry_run_and_on_errors() {
    let s = Scratch::new("gnome-dry");
    s.set_gsetting("org.gnome.mutter", "overlay-key", "''");
    let out = ok(&s.live(&["install", "--with-keys", "--dry-run"]));
    assert!(
        out.contains("unchanged: org.gnome.mutter overlay-key is ''\nwould set: org.gnome.shell.keybindings toggle-overview from ['<Super>s'] to ['<Shift><Control>space']\n"),
        "{out}"
    );
    assert_eq!(s.calls(), "");

    let missing = Scratch::new("gnome-missing");
    std::fs::remove_file(missing.dir.join("gsettings/org.gnome.mutter.overlay-key")).unwrap();
    let out = missing.live(&["install", "--with-keys"]);
    refused(&out, 1, "cannot read org.gnome.mutter overlay-key");

    let broken = Scratch::new("gnome-set-fails");
    broken.stub(
        "gsettings",
        "#!/bin/sh\n[ \"$1\" = get ] && { echo \"'x'\"; exit 0; }\nexit 1\n",
    );
    refused(
        &broken.live(&["install", "--with-keys"]),
        1,
        "cannot set org.gnome.mutter overlay-key",
    );
}

#[test]
fn without_the_keys_no_gnome_setting_is_read_or_written() {
    let s = Scratch::new("gnome-nokeys");
    s.stub(
        "gsettings",
        "#!/bin/sh\necho gsettings must not run >&2\nexit 1\n",
    );
    ok(&s.live(&["install"]));
    ok(&s.live(&["install", "--without-keys"]));
    ok(&s.live(&["uninstall"]));
}
