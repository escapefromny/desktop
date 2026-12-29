//! The stub commands on the installer's PATH. Those that would act on the
//! machine record their calls in `calls.log` and change nothing (`sudo`
//! runs nothing); the build tools record theirs in `build.log` and make
//! stand-ins for what they would build.

use super::{GTK4_LIB, SCHEMA, Scratch, VERSION, write, write_exec};

/// What the stub cargo "builds" for the GTK 4 menus module.
pub const GTK4_BUILT: &str = "\x7fELF gtk4-menus built\n";

/// The commands that would act on the machine, each a stub that records
/// its call and succeeds.
pub const RECORDED: [&str; 8] = [
    "sudo",
    "systemctl",
    "udevadm",
    "modprobe",
    "gnome-extensions",
    "gjs",
    "lsinitramfs",
    "update-initramfs",
];

/// A `systemctl` that reports the units loaded and active.
pub const LOADED: &str =
    "case \"$*\" in *show*) printf 'LoadState=loaded\\nActiveState=active\\n' ;; esac";

pub fn install(s: &Scratch) {
    for program in RECORDED {
        s.stub_case(program, "exit 0");
    }
    s.stub_case("systemctl", LOADED);
    let gsettings = s.dir.join("gsettings");
    let log = s.dir.join("calls.log");
    // gsettings backed by one file per key; a --schemadir must hold a
    // compiled schema, as the real one's would. reset removes the key's
    // file (the stub knows no defaults), so a later get fails.
    s.stub(
        "gsettings",
        &format!(
            "#!/bin/sh\ndir=\nif [ \"$1\" = --schemadir ]; then dir=$2; shift 2\n\
             [ -f \"$dir/gschemas.compiled\" ] || {{ echo \"No such schema “$2”\" >&2; exit 1; }}; fi\n\
             f='{state}'/\"$2.$3\"\ncase $1 in\n\
             get) [ -f \"$f\" ] || {{ echo \"No such key “$3”\" >&2; exit 1; }}; cat \"$f\" ;;\n\
             set) echo \"gsettings ${{dir:+--schemadir $dir }}set $2 $3 $4\" >>'{log}'; printf '%s\\n' \"$4\" >\"$f\" ;;\n\
             reset) echo \"gsettings ${{dir:+--schemadir $dir }}reset $2 $3\" >>'{log}'; rm -f \"$f\" ;;\n\
             *) exit 2 ;;\nesac\n",
            state = gsettings.display(),
            log = log.display()
        ),
    );
    // dconf read: a key's user value, or nothing when it has none.
    s.stub(
        "dconf",
        &format!(
            "#!/bin/sh\n[ \"$1\" = read ] || exit 2\nf='{}'/\"$(echo \"$2\" | tr / _)\"\n\
             [ ! -f \"$f\" ] || cat \"$f\"\n",
            s.dir.join("dconf").display()
        ),
    );
    let build = s.dir.join("build.log");
    s.stub(
        "cargo",
        &format!(
            "#!/bin/sh\necho \"cargo $*\" >>'{log}'\nt=\npk=\n\
             while [ $# -gt 0 ]; do case $1 in --target-dir) t=$2; shift ;; -p) pk=\"$pk $2\"; shift ;; esac; shift; done\n\
             mkdir -p \"$t/release\" || exit 1\n\
             for p in $pk; do case $p in escapefromny) b=snake ;; gtk4-menus) b=libefnygtk4menus.so ;; hauk) b=libhauk.so ;; *) b=$p ;; esac\n\
             cp '{bins}'/\"$b\" \"$t/release/$b\" && chmod 0755 \"$t/release/$b\" || exit 1; done\n",
            log = build.display(),
            bins = s.dir.join("bins").display()
        ),
    );
    s.stub(
        "glib-compile-schemas",
        &format!(
            "#!/bin/sh\necho \"glib-compile-schemas $*\" >>'{}'\n\
             for d; do :; done\ntouch \"$d/gschemas.compiled\"\n",
            build.display()
        ),
    );
    s.set_bin("snake", &snake_bin("built"));
    s.set_bin("efny-dock", &dock_bin("built"));
    s.set_bin("efny-menubar", &menubar_bin("built"));
    s.set_bin("efny-settings", &settings_bin("built"));
    s.set_bin("cabbie", &cabbie_bin(s, "built", 0));
    s.set_bin(GTK4_LIB, GTK4_BUILT);
    s.set_bin("libhauk.so", "hauk built\n");
    s.set_gsetting("org.gnome.mutter", "overlay-key", "'Super_L'");
    s.set_gsetting(
        "org.gnome.shell.keybindings",
        "toggle-overview",
        "['<Super>s']",
    );
    s.set_gsetting(SCHEMA, "keyboard-enabled", "false");
}

/// A snake that reports `VERSION` and is marked with `mark`.
pub fn snake_bin(mark: &str) -> String {
    format!("#!/bin/sh\n# snake {mark}\n[ \"$1\" != --version ] || echo 'snake {VERSION}'\n")
}
/// An efny-dock that reports `VERSION` and is marked with `mark`.
pub fn dock_bin(mark: &str) -> String {
    format!(
        "#!/bin/sh\n# efny-dock {mark}\n[ \"$1\" != --version ] || echo 'efny-dock {VERSION}'\n"
    )
}

/// An efny-menubar that reports `VERSION` and is marked with `mark`.
pub fn menubar_bin(mark: &str) -> String {
    format!(
        "#!/bin/sh\n# efny-menubar {mark}\n[ \"$1\" != --version ] || echo 'efny-menubar {VERSION}'\n"
    )
}

/// An efny-settings that reports `VERSION` and is marked with `mark`.
pub fn settings_bin(mark: &str) -> String {
    format!(
        "#!/bin/sh\n# efny-settings {mark}\n[ \"$1\" != --version ] || echo 'efny-settings {VERSION}'\n"
    )
}

/// A cabbie that reports `VERSION`, is marked with `mark`, and whose
/// `check` records its call and exits with `check_status`.
pub fn cabbie_bin(s: &Scratch, mark: &str, check_status: i32) -> String {
    format!(
        "#!/bin/sh\n# cabbie {mark}\ncase $1 in\n--version) echo 'cabbie {VERSION}' ;;\n\
         check) echo \"cabbie check $2\" >>'{}'; [ {check_status} = 0 ] || echo \"$2/settings.toml:1:1: bad\" >&2; exit {check_status} ;;\nesac\n",
        s.dir.join("build.log").display()
    )
}

impl Scratch {
    /// Puts an executable stub for `program` on the installer's PATH,
    /// ahead of the real one.
    pub fn stub(&self, program: &str, script: &str) {
        write_exec(&self.dir.join("stubs").join(program), script);
    }

    /// A stub for `program` that records its call, then runs `body`: shell
    /// code that may look at "$*" and sets the exit status.
    pub fn stub_case(&self, program: &str, body: &str) {
        self.stub(
            program,
            &format!(
                "#!/bin/sh\necho \"{program} $*\" >>'{}'\n{body}\n",
                self.dir.join("calls.log").display()
            ),
        );
    }

    /// What the stub cargo "builds" for `name` (snake, efny-dock, efny-menubar,
    /// efny-settings, cabbie or `GTK4_LIB`).
    pub fn set_bin(&self, name: &str, script: &str) {
        write(&self.dir.join("bins").join(name), script);
    }

    pub fn set_gsetting(&self, schema: &str, key: &str, value: &str) {
        write(
            &self.dir.join("gsettings").join(format!("{schema}.{key}")),
            &format!("{value}\n"),
        );
    }

    pub fn gsetting(&self, schema: &str, key: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join("gsettings").join(format!("{schema}.{key}")))
            .ok()
            .map(|v| v.trim_end().to_owned())
    }

    /// Gives keyboard-enabled a user value in the stub dconf.
    pub fn set_dconf_keyboard(&self, value: &str) {
        write(
            &self
                .dir
                .join("dconf/_org_gnome_shell_extensions_escapefromny_keyboard-enabled"),
            &format!("{value}\n"),
        );
    }
}
