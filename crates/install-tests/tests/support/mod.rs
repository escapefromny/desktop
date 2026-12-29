//! The installer tests' scratch: a fake checkout (a copy of `install/`
//! whose system paths point under `root/`, the real Cargo.toml and a stub
//! extension), a configs checkout next to it (the installer's default), a
//! HOME, and stub commands first on PATH that record their calls. The
//! installer runs with a cleared environment, so nothing of the machine's
//! (a session bus, a cargo target dir) reaches it.
#![allow(dead_code)]

pub mod check;
pub mod gtk4;
pub mod old;
pub mod repo;
pub mod stubs;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub use check::*;

/// The product version (MR-13), which the fake build reports.
pub const VERSION: &str = "0.2.0";
pub const UUID: &str = "snake@escapefromny";
pub const SCHEMA: &str = "org.gnome.shell.extensions.escapefromny";

/// The installer's system paths, as on a real machine.
pub const SNAKE_EXE: &str = "/usr/local/bin/snake";
pub const SNAKE_UNIT: &str = "/usr/local/lib/systemd/user/snake.service";
pub const CABBIE_EXE: &str = "/usr/local/bin/cabbie";
pub const CABBIE_UNIT: &str = "/usr/local/lib/systemd/user/cabbie.service";
/// The dock, menu bar and settings programs, and the names their new binaries are staged under.
pub const EFNY_DOCK_EXE: &str = "/usr/local/bin/efny-dock";
pub const DOCK_NEW: &str = "/usr/local/bin/.efny-dock.new";
pub const EFNY_MENUBAR_EXE: &str = "/usr/local/bin/efny-menubar";
pub const MENUBAR_NEW: &str = "/usr/local/bin/.efny-menubar.new";
pub const HAUK_SO: &str = "/usr/local/lib/escapefromny/shell/libhauk.so";
pub const HAUK_DIR: &str = "/usr/local/lib/escapefromny/shell";
pub const HAUK_NEW: &str = "/usr/local/lib/escapefromny/shell/.libhauk.so.new";
pub const EFNY_SETTINGS_EXE: &str = "/usr/local/bin/efny-settings";
pub const SETTINGS_NEW: &str = "/usr/local/bin/.efny-settings.new";
pub const SETTINGS_DESKTOP: &str =
    "/usr/local/share/applications/org.escapefromny.Settings.desktop";
pub const SETTINGS_ICONS: &str = "/usr/local/share/icons/hicolor";
pub const SETTINGS_ICON_SIZES: [u32; 7] = [16, 32, 48, 64, 128, 256, 512];

pub fn settings_icon(size: u32) -> String {
    format!("{SETTINGS_ICONS}/{size}x{size}/apps/org.escapefromny.Settings.png")
}
pub const SHARE: &str = "/usr/share/escapefromny";
pub const RULE: &str = "/etc/udev/rules.d/70-cabbie-input.rules";
pub const MODULES: &str = "/etc/modules-load.d/uinput.conf";
pub const MODPROBE: &str = "/etc/modprobe.d/cabbie-hid-apple.conf";
pub const QUIRKS: &str = "/etc/libinput/local-overrides.quirks";
pub const FNMODE: &str = "/sys/module/hid_apple/parameters/fnmode";
/// The GTK 4 menus module, its directory, and the system environment.d
/// directories the installer reads.
pub const GTK4_SO: &str = "/usr/local/lib/escapefromny/gio-modules/libefnygtk4menus.so";
pub const GTK4_DIR: &str = "/usr/local/lib/escapefromny/gio-modules";
pub const GTK4_LIB: &str = "libefnygtk4menus.so";
pub const ENVD_ETC: &str = "/etc/environment.d";
pub const ENVD_RUN: &str = "/run/environment.d";
pub const ENVD_LOCAL: &str = "/usr/local/lib/environment.d";
pub const ENVD_USR: &str = "/usr/lib/environment.d";
/// The user's environment.d file for the GTK 4 menus, under HOME.
pub const GTK4_ENV: &str = ".config/environment.d/60-escapefromny-gtk4-menus.conf";

/// The shells the main flows run under: dash (`sh` on Debian and Ubuntu)
/// and bash. A missing one fails the test that needs it.
pub const SHELLS: [&str; 2] = ["dash", "bash"];

/// The repository root.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn install_dir() -> PathBuf {
    repo_root().join("install")
}

/// A file of the real `install/`.
pub fn asset(name: &str) -> String {
    fs::read_to_string(install_dir().join(name)).unwrap()
}

/// Raw bytes of a file in the real `install/`.
pub fn asset_bytes(name: &str) -> Vec<u8> {
    fs::read(install_dir().join(name)).unwrap()
}

/// cabbie's quirks section as install merges it.
pub fn quirk_block() -> String {
    format!("# cabbie begin\n{}# cabbie end\n", asset("cabbie.quirks"))
}

pub struct Scratch {
    pub dir: PathBuf,
}

impl Scratch {
    pub fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("efny-install-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["home", "tmp", "root", "stubs", "bins", "gsettings"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let s = Scratch { dir };
        repo::fake_checkout(&s);
        repo::configs(&s.configs());
        stubs::install(&s);
        s
    }

    pub fn repo(&self) -> PathBuf {
        self.dir.join("repo")
    }

    /// The configs checkout next to the fake checkout.
    pub fn configs(&self) -> PathBuf {
        self.dir.join("configs")
    }

    pub fn home(&self) -> PathBuf {
        self.dir.join("home")
    }

    pub fn dest(&self) -> PathBuf {
        self.dir.join("dest")
    }

    /// A system path as the installer under test sees it: under `root/`.
    pub fn sys(&self, path: &str) -> String {
        format!("{}{path}", self.dir.join("root").display())
    }

    /// A system path on the scratch's "live" system.
    pub fn live_path(&self, path: &str) -> PathBuf {
        PathBuf::from(self.sys(path))
    }

    /// A system path staged under DESTDIR.
    pub fn staged(&self, path: &str) -> PathBuf {
        PathBuf::from(format!("{}{}", self.dest().display(), self.sys(path)))
    }

    /// Where the extension goes, in the scratch HOME.
    pub fn ext(&self) -> String {
        format!(
            "{}/.local/share/gnome-shell/extensions/{UUID}",
            self.home().display()
        )
    }

    /// The GTK 4 menus env file in the scratch HOME, as the installer
    /// names it.
    pub fn gtk4_env(&self) -> String {
        format!("{}/{GTK4_ENV}", self.home().display())
    }

    pub fn staged_gtk4_env(&self) -> PathBuf {
        PathBuf::from(format!("{}{}", self.dest().display(), self.gtk4_env()))
    }

    /// The env file's line, as the installer writes it for the scratch's
    /// (moved) module directory: in front of any value set elsewhere.
    pub fn gtk4_conf(&self) -> String {
        format!(
            "GIO_EXTRA_MODULES={}${{GIO_EXTRA_MODULES:+:$GIO_EXTRA_MODULES}}\n",
            self.sys(GTK4_DIR)
        )
    }

    /// The plain line earlier installs wrote when nothing else set the
    /// variable, which still counts as the installer's.
    pub fn gtk4_conf_plain(&self) -> String {
        format!("GIO_EXTRA_MODULES={}\n", self.sys(GTK4_DIR))
    }

    pub fn staged_ext(&self) -> PathBuf {
        PathBuf::from(format!("{}{}", self.dest().display(), self.ext()))
    }

    /// What the stubs that act on the machine recorded.
    pub fn calls(&self) -> String {
        fs::read_to_string(self.dir.join("calls.log")).unwrap_or_default()
    }

    /// What the build stubs (cargo, tsc, glib-compile-schemas) and the
    /// built cabbie's `check` recorded.
    pub fn builds(&self) -> String {
        fs::read_to_string(self.dir.join("build.log")).unwrap_or_default()
    }

    /// The installer under `shell` with `args`, a cleared environment
    /// (PATH with the stubs first, HOME, LANG, TMPDIR), run from the
    /// scratch, staged into DESTDIR when `staged`.
    pub fn command(&self, shell: &str, args: &[&str], staged: bool) -> Command {
        self.command_as(shell, &self.repo().join("install/install.sh"), args, staged)
    }

    /// [`Scratch::command`] naming the script as `script`.
    pub fn command_as(&self, shell: &str, script: &Path, args: &[&str], staged: bool) -> Command {
        let mut cmd = Command::new(shell);
        cmd.arg(script)
            .args(args)
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.dir.join("stubs").display()),
            )
            .env("HOME", self.home())
            .env("LANG", "C.UTF-8")
            .env("TMPDIR", self.dir.join("tmp"))
            .current_dir(&self.dir);
        if staged {
            cmd.env("DESTDIR", self.dest());
        }
        cmd
    }

    /// The installer on the scratch's "live" system, under `shell`.
    pub fn live_in(&self, shell: &str, args: &[&str]) -> Output {
        run(&mut self.command(shell, args, false))
    }

    pub fn live(&self, args: &[&str]) -> Output {
        self.live_in("sh", args)
    }

    /// The installer into DESTDIR, under `shell`.
    pub fn stage_in(&self, shell: &str, args: &[&str]) -> Output {
        run(&mut self.command(shell, args, true))
    }

    pub fn stage(&self, args: &[&str]) -> Output {
        self.stage_in("sh", args)
    }

    /// The build directories left in the cache (there should be none).
    pub fn builds_left(&self) -> Vec<String> {
        let cache = self.home().join(".cache/escapefromny");
        match fs::read_dir(cache) {
            Ok(entries) => entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Replaces `from` with `to` in the fake checkout's `install/<file>`,
    /// asserting it was there.
    pub fn patch(&self, file: &str, from: &str, to: &str) {
        let path = self.repo().join("install").join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file} has no {from:?}");
        fs::write(&path, text.replace(from, to)).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Runs `cmd`, failing clearly when its program (a shell) is missing.
pub fn run(cmd: &mut Command) -> Output {
    cmd.output().unwrap_or_else(|e| {
        panic!(
            "cannot run {:?}: {e}; the install tests need dash and bash installed",
            cmd.get_program()
        )
    })
}
