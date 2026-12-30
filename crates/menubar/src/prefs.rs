//! EscapeFromNY's own menu bar settings from `org.gnome.shell.extensions.escapefromny`,
//! read and monitored live via `gsettings --schemadir`.
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use efnyui::thrift::POOLS;

use crate::log;

pub const SCHEMA: &str = "org.gnome.shell.extensions.escapefromny";
pub const OPACITY_KEY: &str = "menubar-opacity";
pub const HIDDEN_ICONS_KEY: &str = "menubar-hidden-icons";
pub const LOGO_KEY: &str = "menubar-logo";
pub const DEFAULT_OPACITY: u8 = 100;

const SCHEMAS_REL: &str = "gnome-shell/extensions/snake@escapefromny/schemas";

/// Built-in right-side status icons that may be hidden from the bar.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum StatusIcon {
    Battery,
    Volume,
    Wifi,
    Bluetooth,
    Tray,
}

impl StatusIcon {
    pub fn parse(id: &str) -> Option<Self> {
        match id.trim() {
            "battery" => Some(Self::Battery),
            "volume" => Some(Self::Volume),
            "wifi" => Some(Self::Wifi),
            "bluetooth" => Some(Self::Bluetooth),
            "tray" => Some(Self::Tray),
            _ => None,
        }
    }
}

/// Live EscapeFromNY menu bar preferences.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prefs {
    /// Background opacity percentage (0 = fully transparent, 100 = solid opaque).
    pub opacity: u8,
    /// Built-in right-side status icons hidden from the bar.
    pub hidden_icons: BTreeSet<StatusIcon>,
    /// The picture in the skull's place, if any.
    pub logo: Option<PathBuf>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { opacity: DEFAULT_OPACITY, hidden_icons: BTreeSet::new(), logo: None }
    }
}

impl Prefs {
    pub fn from(get: impl Fn(&str) -> Option<String>) -> Self {
        let opacity = get(OPACITY_KEY).as_deref().map_or(DEFAULT_OPACITY, parse_opacity);
        let hidden_icons = get(HIDDEN_ICONS_KEY).as_deref().map(parse_hidden_icons).unwrap_or_default();
        let logo = get(LOGO_KEY).as_deref().and_then(parse_logo);
        Self { opacity, hidden_icons, logo }
    }

    pub fn read() -> Self {
        schemas_dir().map_or_else(Self::default, |dir| Self::read_from(&dir))
    }

    pub fn read_from(dir: &Path) -> Self {
        if !dir.join("gschemas.compiled").is_file() {
            return Self::default();
        }
        Self::from(|key| gsettings_get(dir, key))
    }

    pub fn is_hidden(&self, icon: StatusIcon) -> bool {
        self.hidden_icons.contains(&icon)
    }

    pub fn bar_fill(&self) -> u32 {
        bar_fill(self.opacity)
    }
}

/// Computes the RGBA bar background fill (`0x0000_00__`) for `opacity` (0..=100).
pub fn bar_fill(opacity: u8) -> u32 {
    let clamped = u32::from(opacity.min(100));
    (clamped * 255 + 50) / 100
}

/// Parses `gsettings get` output for `menubar-opacity`, clamping to `0..=100`.
pub fn parse_opacity(raw: &str) -> u8 {
    let trimmed = raw.trim();
    let num = trimmed.strip_prefix("int32 ").unwrap_or(trimmed).trim();
    match num.parse::<i32>() {
        Ok(value) => value.clamp(0, 100) as u8,
        Err(_) => DEFAULT_OPACITY,
    }
}

/// Parses `gsettings get` GVariant `as` output into recognized [`StatusIcon`]s.
pub fn parse_hidden_icons(raw: &str) -> BTreeSet<StatusIcon> {
    parse_gvariant_str_array(raw).into_iter().filter_map(|id| StatusIcon::parse(&id)).collect()
}

/// Parses `gsettings get` output for `menubar-logo`.
pub fn parse_logo(raw: &str) -> Option<PathBuf> {
    let path = parse_gvariant_str_array(&format!("[{}]", raw.trim())).into_iter().next()?;
    (!path.is_empty()).then(|| path.into())
}

fn parse_gvariant_str_array(raw: &str) -> Vec<String> {
    let s = raw.trim();
    let s = s.strip_prefix("@as").map(str::trim).unwrap_or(s);
    let Some(inner) = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\'' || c == '"' {
            let quote = c;
            let mut item = String::new();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    if let Some(esc) = chars.next() {
                        item.push(esc);
                    }
                } else if ch == quote {
                    break;
                } else {
                    item.push(ch);
                }
            }
            out.push(item);
        }
    }
    out
}

/// Resolves the extension's compiled schemas directory from the environment.
pub fn schemas_dir() -> Option<PathBuf> {
    schemas_dir_from(std::env::var_os("XDG_DATA_HOME").as_deref(), std::env::var_os("HOME").as_deref())
}

fn schemas_dir_from(xdg_data_home: Option<&OsStr>, home: Option<&OsStr>) -> Option<PathBuf> {
    let xdg = xdg_data_home.filter(|v| !v.is_empty()).map(|d| PathBuf::from(d).join(SCHEMAS_REL));
    let local = home.filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".local/share").join(SCHEMAS_REL));
    match (xdg, local) {
        (Some(x), Some(l)) if !x.join("gschemas.compiled").is_file() && l.join("gschemas.compiled").is_file() => Some(l),
        (Some(x), _) => Some(x),
        (None, l) => l,
    }
}

fn gsettings_get(dir: &Path, key: &str) -> Option<String> {
    let out = Command::new("gsettings")
        .arg("--schemadir")
        .arg(dir)
        .args(["get", SCHEMA, key])
        .env_remove(POOLS)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn relevant_monitor_line(line: &str) -> bool {
    let key = line.split(':').next().map(str::trim).unwrap_or("");
    [OPACITY_KEY, HIDDEN_ICONS_KEY, LOGO_KEY].contains(&key)
}

/// Keeps a `gsettings monitor` child process alive until dropped, then kills
/// and reaps it cleanly so no orphan process or zombie remains.
#[derive(Debug)]
pub struct Watch {
    child: Arc<Mutex<Option<Child>>>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    /// Terminates the monitor child process and waits for the reader thread to exit.
    pub fn stop(&mut self) {
        reap_child(&self.child);
        if let Some(thread) = self.thread.take()
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop();
    }
}

fn reap_child(slot: &Mutex<Option<Child>>) {
    if let Some(mut child) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Watches `org.gnome.shell.extensions.escapefromny` live on a background thread.
/// Returns `None` if the schema directory or `gsettings` is unavailable.
pub fn watch(changed: impl Fn(Prefs) -> bool + Send + 'static) -> Option<Watch> {
    let dir = schemas_dir()?;
    watch_in(dir, changed)
}

pub fn watch_in(dir: PathBuf, changed: impl Fn(Prefs) -> bool + Send + 'static) -> Option<Watch> {
    if !dir.join("gschemas.compiled").is_file() {
        log::line(format_args!("going without EscapeFromNY bar settings monitor: no compiled schema in {}", dir.display()));
        return None;
    }
    let mut cmd = Command::new("gsettings");
    cmd.arg("--schemadir").arg(&dir).args(["monitor", SCHEMA]);
    watch_command(cmd, move |line| {
        if !relevant_monitor_line(line) {
            return true;
        }
        changed(Prefs::read_from(&dir))
    })
}

fn watch_command(mut cmd: Command, on_line: impl Fn(&str) -> bool + Send + 'static) -> Option<Watch> {
    let mut child = match cmd.env_remove(POOLS).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(child) => child,
        Err(e) => {
            log::line(format_args!("going without EscapeFromNY bar settings monitor: {e}"));
            return None;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let shared = Arc::new(Mutex::new(Some(child)));
    let reader_child = Arc::clone(&shared);
    let spawned = std::thread::Builder::new().name("efny-prefs-watch".into()).spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) if !on_line(&line) => break,
                Ok(_) => {}
            }
        }
        reap_child(&reader_child);
    });
    match spawned {
        Ok(thread) => Some(Watch { child: shared, thread: Some(thread) }),
        Err(e) => {
            log::line(format_args!("going without EscapeFromNY bar settings monitor: {e}"));
            reap_child(&shared);
            None
        }
    }
}

#[cfg(test)]
mod tests;
