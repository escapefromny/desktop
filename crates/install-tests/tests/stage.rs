//! install.sh into a scratch DESTDIR: every file it installs, with its
//! mode, and nothing else; nothing live runs. Nothing here touches the
//! machine (see support/mod.rs).

mod support;

use std::fs;

use support::repo::{ACCELS, BORDERS, KEYS, MENUS};
use support::*;

/// Every file a full install stages, as (system path, text, mode); the
/// binaries are the stub build's.
fn every_file(s: &Scratch, keys: bool) -> Vec<(String, String, u32)> {
    let mut files = vec![
        (SNAKE_EXE.to_owned(), stubs::snake_bin("built"), 0o755),
        (SNAKE_UNIT.to_owned(), asset("snake.service"), 0o644),
        (EFNY_DOCK_EXE.to_owned(), stubs::dock_bin("built"), 0o755),
        (
            EFNY_MENUBAR_EXE.to_owned(),
            stubs::menubar_bin("built"),
            0o755,
        ),
        (
            EFNY_SETTINGS_EXE.to_owned(),
            stubs::settings_bin("built"),
            0o755,
        ),
        (HAUK_SO.to_owned(), "hauk built\n".to_owned(), 0o644),
        (
            SETTINGS_DESKTOP.to_owned(),
            asset("org.escapefromny.Settings.desktop"),
            0o644,
        ),
    ];
    for (dir, list) in [
        ("menus", &MENUS[..]),
        ("accels", &ACCELS[..]),
        ("borders", &BORDERS[..]),
    ] {
        for (name, text) in list {
            files.push((format!("{SHARE}/{dir}/{name}"), text.to_string(), 0o644));
        }
    }
    if keys {
        for (name, text) in KEYS {
            files.push((format!("{SHARE}/keys/{name}"), text.to_owned(), 0o644));
        }
        files.extend([
            (
                CABBIE_EXE.to_owned(),
                stubs::cabbie_bin(s, "built", 0),
                0o755,
            ),
            (CABBIE_UNIT.to_owned(), asset("cabbie.service"), 0o644),
            (RULE.to_owned(), asset("70-cabbie-input.rules"), 0o644),
            (MODULES.to_owned(), asset("uinput.conf"), 0o644),
            (MODPROBE.to_owned(), asset("hid-apple.conf"), 0o644),
            (QUIRKS.to_owned(), quirk_block(), 0o644),
        ]);
    }
    files
}

fn stages_everything(shell: &str, keys: bool) {
    let s = Scratch::new(&format!("stage-{shell}-{keys}"));
    let args: &[&str] = if keys {
        &["install", "--with-keys"]
    } else {
        &["install"]
    };
    let out = ok(&s.stage_in(shell, args));
    assert!(
        out.contains("\ninstalled EscapeFromNY 0.2.0."),
        "{shell}\n{out}"
    );
    let files = every_file(&s, keys);
    for (path, text, want) in &files {
        let staged = s.staged(path);
        assert_eq!(read(&staged), *text, "{shell} {path}");
        assert_eq!(mode(&staged), *want, "{shell} {path}");
    }
    let icons: Vec<String> = SETTINGS_ICON_SIZES
        .iter()
        .map(|&sz| settings_icon(sz))
        .collect();
    for (&sz, path) in SETTINGS_ICON_SIZES.iter().zip(&icons) {
        let staged = s.staged(path);
        assert_eq!(
            fs::read(&staged).unwrap(),
            asset_bytes(&format!("icons/settings-{sz}.png")),
            "{shell} {path}"
        );
        assert_eq!(mode(&staged), 0o644, "{shell} {path}");
    }
    for dir in ["", "/menus", "/accels", "/borders"] {
        assert_eq!(mode(&s.staged(&format!("{SHARE}{dir}"))), 0o755, "{dir}");
    }
    if keys {
        for dir in ["keys", "keys/keymaps", "keys/modmaps"] {
            assert_eq!(mode(&s.staged(&format!("{SHARE}/{dir}"))), 0o755, "{dir}");
        }
    }
    // Nothing else under the root: no FORMAT.md, .gitkeep, script or lib/.
    let root = s.staged("");
    let mut staged: Vec<String> = tree_files(&root)
        .into_iter()
        .map(|(p, _)| format!("/{p}"))
        .collect();
    staged.sort();
    let mut want: Vec<String> = files
        .iter()
        .map(|(p, ..)| p.clone())
        .chain(icons.iter().cloned())
        .collect();
    want.sort();
    assert_eq!(staged, want, "{shell}");
    // The extension, built from this checkout, in the user's directory.
    let ext = s.staged_ext();
    assert_eq!(
        tree_files(&ext)
            .into_iter()
            .map(|(p, _)| p)
            .collect::<Vec<_>>(),
        [
            "extension.js",
            "metadata.json",
            "schemas/gschemas.compiled",
            "schemas/org.gnome.shell.extensions.escapefromny.gschema.xml",
            "stylesheet.css",
            "window-buttons/gtk-4.0/buttons.css",
            "window-buttons/reset.js",
        ],
        "{shell}"
    );
    assert_eq!(
        tree_files(&s.dest()).len(),
        files.len() + icons.len() + 7,
        "{shell}: nothing outside the root and the extension"
    );
    assert_eq!(s.calls(), "", "{shell}: nothing live may run under DESTDIR");
    assert!(!out.contains("+ sudo"), "{shell}\n{out}");
    assert!(
        s.builds_left().is_empty(),
        "{shell}: the build dir goes at exit"
    );
    let mut skipped = vec![
        "systemctl --user daemon-reload\n",
        "systemctl --user enable snake.service\n",
        "systemctl --user try-restart snake.service\n",
        "gnome-extensions enable snake@escapefromny\n",
    ];
    if keys {
        skipped.extend([
            "sudo udevadm control --reload\n",
            "sudo udevadm trigger --subsystem-match=input\n",
            "sudo udevadm trigger --sysname-match=uinput\n",
            "sudo modprobe uinput\n",
            "sudo update-initramfs -u (if ",
            "systemctl --user enable cabbie.service\n",
            "systemctl --user try-restart cabbie.service\n",
            "gsettings set org.gnome.mutter overlay-key ''\n",
            "gsettings set org.gnome.shell.keybindings toggle-overview ['<Shift><Control>space']\n",
            "gsettings --schemadir ",
        ]);
    } else {
        assert!(!out.contains("cabbie"), "{shell}: no keys part\n{out}");
    }
    for step in skipped {
        assert!(
            out.contains(&format!("skip (DESTDIR): {step}")),
            "{shell} {step}\n{out}"
        );
    }
}

#[test]
fn destdir_install_stages_every_file_and_runs_nothing_live() {
    for shell in SHELLS {
        stages_everything(shell, false);
        stages_everything(shell, true);
    }
}

#[test]
fn installing_again_changes_nothing_and_keeps_foreign_quirks() {
    let s = Scratch::new("idem");
    let foreign = "# local\n[Some Touchpad]\nMatchName=Foo\nAttrPalmPressureThreshold=150\n\n\n";
    write(&s.staged(QUIRKS), foreign);
    ok(&s.stage(&["install", "--with-keys"]));
    let first = tree_files(&s.dest());
    assert_eq!(
        read(&s.staged(QUIRKS)),
        format!(
            "{}\n{}",
            foreign.trim_end_matches('\n').to_owned() + "\n",
            quirk_block()
        )
    );
    let out = ok(&s.stage(&["install"]));
    assert!(out.contains("# Mac keys: installed, so upgraded"), "{out}");
    assert_eq!(tree_files(&s.dest()), first);
    assert!(
        out.contains(&format!("unchanged: {}", s.sys(MODPROBE))),
        "{out}"
    );

    // An outdated cabbie block in the middle is replaced, not duplicated.
    let stale = "[A]\nMatchName=a\n# cabbie begin\n[old]\n# cabbie end\n\n[B]\nMatchName=b\n";
    fs::write(s.staged(QUIRKS), stale).unwrap();
    ok(&s.stage(&["install"]));
    assert_eq!(
        read(&s.staged(QUIRKS)),
        format!("[A]\nMatchName=a\n\n[B]\nMatchName=b\n\n{}", quirk_block())
    );
}

#[test]
fn installing_again_replaces_the_binaries_units_and_extension() {
    let s = Scratch::new("again");
    ok(&s.stage(&["install", "--with-keys"]));
    s.set_bin("snake", &stubs::snake_bin("v2"));
    s.set_bin("cabbie", &stubs::cabbie_bin(&s, "v2", 0));
    s.set_bin("efny-dock", &stubs::dock_bin("v2"));
    s.set_bin("efny-menubar", &stubs::menubar_bin("v2"));
    s.set_bin("efny-settings", &stubs::settings_bin("v2"));
    fs::write(s.staged(SNAKE_UNIT), "stale\n").unwrap();
    fs::write(s.staged(CABBIE_UNIT), "stale\n").unwrap();
    fs::write(s.staged(SETTINGS_DESKTOP), "stale\n").unwrap();
    write(&s.staged_ext().join("stray.js"), "// stray\n");
    ok(&s.stage(&["install"]));
    assert_eq!(read(&s.staged(SNAKE_EXE)), stubs::snake_bin("v2"));
    assert_eq!(read(&s.staged(CABBIE_EXE)), stubs::cabbie_bin(&s, "v2", 0));
    assert_eq!(read(&s.staged(EFNY_DOCK_EXE)), stubs::dock_bin("v2"));
    assert_eq!(read(&s.staged(EFNY_MENUBAR_EXE)), stubs::menubar_bin("v2"));
    assert_eq!(
        read(&s.staged(EFNY_SETTINGS_EXE)),
        stubs::settings_bin("v2")
    );
    assert_eq!(
        read(&s.staged(SETTINGS_DESKTOP)),
        asset("org.escapefromny.Settings.desktop")
    );
    assert_eq!(read(&s.staged(SNAKE_UNIT)), asset("snake.service"));
    assert_eq!(read(&s.staged(CABBIE_UNIT)), asset("cabbie.service"));
    assert!(!s.staged_ext().join("stray.js").exists());
    assert!(s.staged_ext().join("extension.js").is_file());
}
