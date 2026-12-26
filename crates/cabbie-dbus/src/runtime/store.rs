//! `runtime.toml` on disk: where it lives, loading it, and replacing it
//! atomically.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use cabbie_config::settings::SettingError;
use cabbie_config::{Feature, Setting, SettingValue};

use super::RuntimeState;

/// The runtime state file, under the XDG state directory's `cabbie/`.
pub const RUNTIME_FILE: &str = "runtime.toml";

/// Where `runtime.toml` lives: `$XDG_STATE_HOME/cabbie/runtime.toml` when
/// `XDG_STATE_HOME` is set to an absolute path, otherwise
/// `$HOME/.local/state/cabbie/runtime.toml`. A relative or empty
/// `XDG_STATE_HOME` is ignored, as the XDG base directory spec requires.
/// `None` when neither gives a location.
pub fn runtime_path(xdg_state_home: Option<&OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    let state = xdg_state_home
        .map(Path::new)
        .filter(|p| p.is_absolute())
        .map(Path::to_path_buf)
        .or_else(|| {
            home.filter(|h| !h.as_os_str().is_empty())
                .map(|h| h.join(".local/state"))
        })?;
    Some(state.join("cabbie").join(RUNTIME_FILE))
}

/// The runtime state and the file it is kept in.
#[derive(Debug)]
pub struct RuntimeStore {
    path: PathBuf,
    state: RuntimeState,
}

impl RuntimeStore {
    /// Loads `path`. A missing file is an empty state. Anything else that
    /// keeps part or all of the file from being used (unreadable, not
    /// UTF-8, bad TOML, unknown or invalid entries) is ignored, and
    /// described in one diagnostic line; it is never fatal.
    pub fn load(path: impl Into<PathBuf>) -> (RuntimeStore, Option<String>) {
        let path = path.into();
        let (state, problems) = match fs::read(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (RuntimeState::default(), vec![]),
            Err(e) => (RuntimeState::default(), vec![format!("cannot read: {e}")]),
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => RuntimeState::parse(&text),
                Err(_) => (RuntimeState::default(), vec!["not valid UTF-8".into()]),
            },
        };
        let diagnostic = (!problems.is_empty())
            .then(|| format!("{}: ignored {}", path.display(), problems.join("; ")));
        (RuntimeStore { path, state }, diagnostic)
    }

    /// The file this store writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The current runtime values.
    pub fn state(&self) -> &RuntimeState {
        &self.state
    }

    /// Records `feature` as `on` and saves the file if that changed it. The
    /// value is kept in memory even when saving fails.
    pub fn set_feature(&mut self, feature: Feature, on: bool) -> io::Result<()> {
        if self.state.set_feature(feature, on) {
            self.save()?;
        }
        Ok(())
    }

    /// Records `setting` as `value` and saves the file if that changed it.
    /// An invalid value changes nothing. A valid one is kept in memory even
    /// when saving fails.
    pub fn set_setting(&mut self, setting: Setting, value: SettingValue) -> Result<(), StoreError> {
        if self.state.set_setting(setting, value)? {
            self.save()?;
        }
        Ok(())
    }

    /// Writes the state to the file atomically: a temporary file in the
    /// same directory, synced, then renamed over the old one, so a reader
    /// or a crash sees either the old file or the new one, never a mix.
    /// Missing parent directories are created.
    pub fn save(&self) -> io::Result<()> {
        write_atomic(&self.path, self.state.to_toml().as_bytes())
    }
}

/// Why [`RuntimeStore::set_setting`] failed.
#[derive(Debug)]
pub enum StoreError {
    /// The value is not one the setting takes; nothing changed.
    Invalid(SettingError),
    /// The value was recorded but the file could not be written.
    Io(io::Error),
}

impl From<SettingError> for StoreError {
    fn from(e: SettingError) -> Self {
        StoreError::Invalid(e)
    }
}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> Self {
        StoreError::Io(e)
    }
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Invalid(e) => e.fmt(f),
            StoreError::Io(e) => write!(f, "cannot save runtime state: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let written = (|| {
        let mut file = File::create(&tmp)?;
        file.write_all(contents)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written?;
    // Make the rename itself durable. Not every filesystem can sync a
    // directory; the file is already in place, so that is not an error.
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}
