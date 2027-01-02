//! `gsettings` CLI store for reading, writing, resetting, and monitoring settings.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use super::gvariant;
use super::monitor::Monitor;
use super::{DesktopSettings, FolderStack, SCHEMA_ID, keys};

const EXTENSION_SCHEMAS_REL: &str =
    ".local/share/gnome-shell/extensions/snake@escapefromny/schemas";

/// Reads, writes, resets, and monitors `org.gnome.shell.extensions.escapefromny` via `gsettings`.
#[derive(Clone, Debug)]
pub struct Store {
    schema_dir: Option<PathBuf>,
}

impl Store {
    /// Discovers the compiled GSettings schema directory from:
    /// 1. `$EFNY_SCHEMA_DIR`
    /// 2. `$HOME/.local/share/gnome-shell/extensions/snake@escapefromny/schemas`
    /// 3. Development checkout fallback (`<manifest>/../../extension/schemas`)
    pub fn discover() -> Self {
        let xdg_data = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let schema_dir = discover_schema_dir(
            std::env::var_os("EFNY_SCHEMA_DIR").map(PathBuf::from),
            xdg_data,
            std::env::var_os("HOME").map(PathBuf::from),
            Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extension/schemas")),
        );
        Self { schema_dir }
    }

    /// Uses an explicit `--schemadir` path (useful for tests or custom installs).
    pub fn with_schema_dir(schema_dir: PathBuf) -> Self {
        Self {
            schema_dir: Some(schema_dir),
        }
    }

    /// Returns the discovered `--schemadir`, if any.
    pub fn schema_dir(&self) -> Option<&Path> {
        self.schema_dir.as_deref()
    }

    /// Loads all user-facing settings, falling back to schema defaults for any unreadable key.
    pub fn load(&self) -> DesktopSettings {
        let mut s = DesktopSettings::default();
        if let Some(v) = self.get_bool(keys::MENUBAR_ENABLED) {
            s.menubar_enabled = v;
        }
        if let Some(v) = self.get_bool(keys::DOCK_ENABLED) {
            s.dock_enabled = v;
        }
        if let Some(v) = self.get_bool(keys::KEYBOARD_ENABLED) {
            s.keyboard_enabled = v;
        }
        if let Some(v) = self.get_bool(keys::WINDOW_BUTTONS_ENABLED) {
            s.window_buttons_enabled = v;
        }
        if let Some(v) = self.get_bool(keys::KEYS_ENABLED) {
            s.keys_enabled = v;
        }

        if let Some(v) = self.get_int(keys::MENUBAR_OPACITY) {
            s.menubar_opacity = v.clamp(0, 100);
        }
        if let Some(v) = self.get_strv(keys::MENUBAR_HIDDEN_ICONS) {
            s.menubar_hidden_icons = v;
        }
        if let Some(v) = self.get_string(keys::MENUBAR_LOGO) {
            s.menubar_logo = v;
        }

        if let Some(v) = self.get_int(keys::DOCK_ICON_SIZE) {
            s.dock_icon_size = v.clamp(16, 128);
        }
        if let Some(v) = self.get_int(keys::DOCK_MAGNIFICATION) {
            s.dock_magnification = v.clamp(0, 128);
        }
        if let Some(v) = self.get_int(keys::DOCK_OPACITY) {
            s.dock_opacity = v.clamp(0, 100);
        }
        if let Some(v) = self.get_int(keys::DOCK_GRID_OPACITY) {
            s.dock_grid_opacity = v.clamp(0, 100);
        }
        if let Some(v) = self.get_bool(keys::DOCK_SHOW_INDICATORS) {
            s.dock_show_indicators = v;
        }
        if let Some(v) = self.get_bool(keys::DOCK_ANIMATE_OPENING) {
            s.dock_animate_opening = v;
        }
        if let Some(v) = self.get_bool(keys::DOCK_SHOW_RECENT) {
            s.dock_show_recent = v;
        }
        if let Some(v) = self.get_bool(keys::DOCK_SHOW_APPS_BUTTON) {
            s.dock_show_apps_button = v;
        }
        if let Some(v) = self.get_bool(keys::DOCK_STACKS_SHOW_APPLICATIONS) {
            s.dock_stacks_show_applications = v;
        }
        if let Some(v) = self.get_string(keys::DOCK_STACKS_APPLICATIONS_ORDER) {
            s.dock_stacks_applications_order = v;
        }
        if let Some(v) = self.get_string(keys::DOCK_STACKS_APPLICATIONS_DISPLAY) {
            s.dock_stacks_applications_display = v;
        }
        if let Some(v) = self.get_string(keys::DOCK_STACKS_APPLICATIONS_VIEW) {
            s.dock_stacks_applications_view = v;
        }
        if let Some(v) = self.get_stacks() {
            s.dock_stacks = v;
        }

        if let Some(v) = self.get_strv(keys::TOGGLE_MAC_KEYS) {
            s.toggle_mac_keys = v;
        }
        if let Some(v) = self.get_strv(keys::QUIT_APP) {
            s.quit_app = v;
        }
        if let Some(v) = self.get_strv(keys::HIDE_APP) {
            s.hide_app = v;
        }
        if let Some(v) = self.get_strv(keys::HIDE_OTHERS) {
            s.hide_others = v;
        }
        if let Some(v) = self.get_strv(keys::KEY_MISSION_CONTROL) {
            s.key_mission_control = v;
        }
        if let Some(v) = self.get_strv(keys::KEY_LAUNCHPAD) {
            s.key_launchpad = v;
        }
        s
    }

    pub fn set_bool(&self, key: &str, value: bool) -> Result<()> {
        self.run_set(key, &gvariant::format_bool(value))
    }

    pub fn set_int(&self, key: &str, value: i32) -> Result<()> {
        self.run_set(key, &gvariant::format_i32(value))
    }

    pub fn set_string(&self, key: &str, value: &str) -> Result<()> {
        self.run_set(key, &gvariant::format_string(value))
    }

    pub fn set_strv(&self, key: &str, values: &[String]) -> Result<()> {
        self.run_set(key, &gvariant::format_strv(values))
    }

    pub fn set_stacks(&self, stacks: &[FolderStack]) -> Result<()> {
        let dicts: Vec<_> = stacks.iter().map(FolderStack::to_dict).collect();
        self.run_set(keys::DOCK_STACKS, &gvariant::format_dict_array(&dicts))
    }

    pub fn reset(&self, key: &str) -> Result<()> {
        let mut cmd = self.base_command();
        cmd.args(["reset", SCHEMA_ID, key]);
        run_status(&mut cmd, &format!("gsettings reset {key}"))
    }

    /// Spawns `gsettings monitor` on a background thread and emits changed key names.
    pub fn watch(&self) -> Result<Monitor> {
        let mut cmd = self.base_command();
        cmd.args(["monitor", SCHEMA_ID])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        Monitor::spawn(cmd)
    }

    fn base_command(&self) -> Command {
        let mut cmd = Command::new("gsettings");
        if let Some(dir) = &self.schema_dir {
            cmd.arg("--schemadir").arg(dir);
        }
        cmd
    }

    fn get_raw(&self, key: &str) -> Option<String> {
        let mut cmd = self.base_command();
        let out = cmd.args(["get", SCHEMA_ID, key]).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }

    fn get_bool(&self, key: &str) -> Option<bool> {
        gvariant::parse_bool(&self.get_raw(key)?).ok()
    }

    fn get_int(&self, key: &str) -> Option<i32> {
        gvariant::parse_i32(&self.get_raw(key)?).ok()
    }

    fn get_string(&self, key: &str) -> Option<String> {
        gvariant::parse_string(&self.get_raw(key)?).ok()
    }

    /// Reads a single GSettings string-array (`as`) key.
    pub fn get_strv(&self, key: &str) -> Option<Vec<String>> {
        gvariant::parse_strv(&self.get_raw(key)?).ok()
    }

    fn get_stacks(&self) -> Option<Vec<FolderStack>> {
        let dicts = gvariant::parse_dict_array(&self.get_raw(keys::DOCK_STACKS)?).ok()?;
        Some(
            dicts
                .into_iter()
                .filter_map(FolderStack::from_dict)
                .collect(),
        )
    }

    fn run_set(&self, key: &str, encoded: &str) -> Result<()> {
        let mut cmd = self.base_command();
        cmd.args(["set", SCHEMA_ID, key, encoded]);
        run_status(&mut cmd, &format!("gsettings set {key}"))
    }
}

fn discover_schema_dir(
    env_dir: Option<PathBuf>,
    xdg_data_home: Option<PathBuf>,
    home: Option<PathBuf>,
    dev_dir: Option<PathBuf>,
) -> Option<PathBuf> {
    let candidates = [
        env_dir.filter(|p| !p.as_os_str().is_empty()),
        xdg_data_home.map(|d| d.join("gnome-shell/extensions/snake@escapefromny/schemas")),
        home.map(|h| h.join(EXTENSION_SCHEMAS_REL)),
        dev_dir,
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|dir| dir.join("gschemas.compiled").is_file())
}

fn run_status(cmd: &mut Command, label: &str) -> Result<()> {
    let out = cmd
        .output()
        .with_context(|| format!("failed to run {label}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        bail!("{label} failed: {}", stderr.trim());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_discovery_prefers_env_then_home_then_dev() {
        let env_dir = tempfile::tempdir().unwrap();
        let home_dir = tempfile::tempdir().unwrap();
        let dev_dir = tempfile::tempdir().unwrap();

        let home_schemas = home_dir.path().join(EXTENSION_SCHEMAS_REL);
        std::fs::create_dir_all(&home_schemas).unwrap();
        std::fs::write(dev_dir.path().join("gschemas.compiled"), b"dev").unwrap();

        let found = discover_schema_dir(
            Some(env_dir.path().to_path_buf()),
            None,
            Some(home_dir.path().to_path_buf()),
            Some(dev_dir.path().to_path_buf()),
        );
        assert_eq!(found.as_deref(), Some(dev_dir.path()));

        std::fs::write(home_schemas.join("gschemas.compiled"), b"home").unwrap();
        let found = discover_schema_dir(
            Some(env_dir.path().to_path_buf()),
            None,
            Some(home_dir.path().to_path_buf()),
            Some(dev_dir.path().to_path_buf()),
        );
        assert_eq!(found.as_deref(), Some(home_schemas.as_path()));

        std::fs::write(env_dir.path().join("gschemas.compiled"), b"env").unwrap();
        let found = discover_schema_dir(
            Some(env_dir.path().to_path_buf()),
            None,
            Some(home_dir.path().to_path_buf()),
            Some(dev_dir.path().to_path_buf()),
        );
        assert_eq!(found.as_deref(), Some(env_dir.path()));
    }
}
