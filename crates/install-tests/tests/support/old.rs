//! A machine as today's separate installs left it (devpc): snake's and
//! cabbie's binaries and units, cabbie's system files, the keys tree from
//! cabbie's `defaults/`, the menus and accels from snake's installer, and
//! the extension from `just install` in extension/, each with something a
//! new install must not leave behind.

use super::{
    CABBIE_EXE, CABBIE_UNIT, MODPROBE, MODULES, QUIRKS, RULE, SHARE, SNAKE_EXE, SNAKE_UNIT,
    Scratch, asset, quirk_block, write, write_exec,
};

/// Someone else's section in the quirks file, kept through everything.
pub const THEIR_QUIRKS: &str = "[Theirs]\nMatchName=Foo\n";

/// Files only the old install had, which an upgrade must remove.
pub const STALE: [&str; 4] = [
    "/usr/share/escapefromny/keys/keymaps/99-dropped.toml",
    "/usr/share/escapefromny/menus/gone.json",
    "/usr/share/escapefromny/accels/gone.json",
    "/usr/share/escapefromny/.menus.new/leftover.json",
];

impl Scratch {
    /// The old layout on the "live" system (`staged` false) or under
    /// DESTDIR, with the keys part when `keys`.
    pub fn old_install(&self, staged: bool, keys: bool) {
        let at = |path: &str| {
            if staged {
                self.staged(path)
            } else {
                self.live_path(path)
            }
        };
        write_exec(&at(SNAKE_EXE), "#!/bin/sh\n# snake 0.1.0, old\n");
        write(&at(SNAKE_UNIT), "# snake's unit, old\n");
        write(&at(&format!("{SHARE}/menus/names.json")), "{\"old\": 1}\n");
        write(&at(&format!("{SHARE}/menus/gone.json")), "{}\n");
        write(&at(&format!("{SHARE}/accels/gone.json")), "[]\n");
        write(&at(&format!("{SHARE}/.menus.new/leftover.json")), "{}\n");
        if keys {
            write_exec(&at(CABBIE_EXE), "#!/bin/sh\n# cabbie 0.1.1, old\n");
            write(&at(CABBIE_UNIT), "# cabbie's unit, old\n");
            write(&at(RULE), &asset("70-cabbie-input.rules"));
            write(&at(MODULES), &asset("uinput.conf"));
            write(&at(MODPROBE), &asset("hid-apple.conf"));
            write(
                &at(QUIRKS),
                &format!(
                    "{THEIR_QUIRKS}\n{}",
                    quirk_block().replace("internal", "old")
                ),
            );
            write(&at(&format!("{SHARE}/keys/settings.toml")), "# old\n");
            write(
                &at(&format!("{SHARE}/keys/keymaps/99-dropped.toml")),
                "# old\n",
            );
        }
        let ext = if staged {
            self.staged_ext()
        } else {
            std::path::PathBuf::from(self.ext())
        };
        write(
            &ext.join("metadata.json"),
            "{\"uuid\": \"snake@escapefromny\"}\n",
        );
        write(&ext.join("stale.js"), "// old\n");
        write(&ext.join("window-buttons/reset.js"), "// old reset\n");
    }
}
