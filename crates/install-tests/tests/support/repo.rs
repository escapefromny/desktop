//! The fake checkout the installer runs from, and the configs checkout
//! next to it.

use std::fs;
use std::path::Path;

use super::{Scratch, VERSION, install_dir, repo_root, write, write_exec};

/// The configs checkout's data files, as (path, text). Each data
/// directory also holds a FORMAT.md, and borders/ a .gitkeep, which are
/// not to be installed.
pub const MENUS: [(&str, &str); 2] = [
    ("names.json", "{\"org.x.App\": \"App\"}\n"),
    ("org.x.App.json", "{\"format\": 2}\n"),
];
pub const ACCELS: [(&str, &str); 1] = [("org.x.App.json", "{\"format\": 1}\n")];
pub const BORDERS: [(&str, &str); 1] = [("RustDesk.json", "{\"rustdesk\": {}}\n")];
pub const KEYS: [(&str, &str); 4] = [
    ("settings.toml", "# settings\n"),
    ("groups.toml", "# groups\n"),
    ("keymaps/10-a.toml", "# a\n"),
    ("modmaps/10-b.toml", "# b\n"),
];

/// A copy of `install/` whose system paths point under the scratch's
/// `root/`, the real Cargo.toml, and an extension with a stub `tsc`.
pub fn fake_checkout(s: &Scratch) {
    let repo = s.repo();
    copy_tree(&install_dir(), &repo.join("install"));
    let script = repo.join("install/install.sh");
    let text = fs::read_to_string(&script).unwrap();
    let (head, rest) = text.split_once("# --- paths").unwrap();
    let (paths, tail) = rest.split_once("# --- end paths ---").unwrap();
    let root = s.dir.join("root").display().to_string();
    let moved = paths.replace("=/", &format!("={root}/"));
    assert_eq!(
        moved.matches(&format!("={root}/")).count(),
        18,
        "every path in install.sh's paths block is moved"
    );
    fs::write(
        &script,
        format!("{head}# --- paths{moved}# --- end paths ---{tail}"),
    )
    .unwrap();
    fs::copy(repo_root().join("Cargo.toml"), repo.join("Cargo.toml")).unwrap();

    let ext = repo.join("extension");
    write(&ext.join("tsconfig.json"), "{}\n");
    write(
        &ext.join("resources/metadata.json"),
        &format!(
            "{{\n    \"uuid\": \"snake@escapefromny\",\n    \"version-name\": \"{VERSION}\",\n    \"shell-version\": [\"50\"]\n}}\n"
        ),
    );
    write(&ext.join("resources/stylesheet.css"), "/* css */\n");
    write(
        &ext.join("resources/window-buttons/gtk-4.0/buttons.css"),
        "/* buttons */\n",
    );
    write(
        &ext.join("schemas/org.gnome.shell.extensions.escapefromny.gschema.xml"),
        "<schemalist/>\n",
    );
    write(
        &ext.join("src/roundedCorners/effect/shader/rounded.frag"),
        "// frag\n",
    );
    write(&ext.join("src/extension.ts"), "// not compiled here\n");
    write_exec(
        &ext.join("node_modules/.bin/tsc"),
        &format!(
            "#!/bin/sh\necho \"tsc $*\" >>'{log}'\nout=\n\
             while [ $# -gt 0 ]; do case $1 in --outDir) out=$2; shift ;; esac; shift; done\n\
             mkdir -p \"$out/window-buttons\" || exit 1\n\
             echo '// built' >\"$out/extension.js\"\n\
             echo '// built' >\"$out/prefs.js\"\n\
             echo '// reset' >\"$out/window-buttons/reset.js\"\n",
            log = s.dir.join("build.log").display()
        ),
    );
}

/// The configs checkout: the data above plus files no reader reads.
pub fn configs(root: &Path) {
    for (dir, files) in [
        ("menus", &MENUS[..]),
        ("accels", &ACCELS[..]),
        ("borders", &BORDERS[..]),
        ("keys", &KEYS[..]),
    ] {
        write(&root.join(dir).join("FORMAT.md"), "# not data\n");
        for (path, text) in files {
            write(&root.join(dir).join(path), text);
        }
    }
    write(&root.join("borders/.gitkeep"), "");
    write(&root.join("README.md"), "# configs\n");
}

/// Copies the directory `from` to `to`, recursively, keeping modes.
pub fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            fs::copy(&path, target).unwrap();
        }
    }
}
