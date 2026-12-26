//! Reading config trees from disk and merging them by filename.
//!
//! ```no_run
//! use std::path::Path;
//!
//! let roots = cabbie_config::default_roots(Some(Path::new("/home/me")));
//! match cabbie_config::load(&roots) {
//!     Ok(config) => println!("{} keymaps", config.keymaps().len()),
//!     Err(errors) => eprintln!("{errors}"),
//! }
//! ```

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::{Config, Source, Sources};
use crate::error::{Error, Errors, Location};
use crate::{GROUPS_FILE, KEYMAPS_DIR, MODMAPS_DIR, SETTINGS_FILE, shipped_root, user_root};

/// The trees cabbie loads, lowest priority first: the shipped tree, then
/// the user tree under `home` when there is one.
pub fn default_roots(home: Option<&Path>) -> Vec<PathBuf> {
    let mut roots = vec![shipped_root().to_path_buf()];
    roots.extend(home.map(user_root));
    roots
}

/// Loads and validates the merge of `roots`, lowest priority first.
///
/// A file in a later root replaces the file with the same name in an
/// earlier one: `settings.toml` and `groups.toml` whole, and keymap and
/// modmap files one by one. Keymap and modmap files are evaluated in
/// filename order (byte order) across all roots. A missing root, or a
/// root without `keymaps/` or `modmaps/`, contributes nothing; only files
/// ending in `.toml` and not starting with `.` are read.
///
/// Files that cannot be read are reported (as `path: reason`) and left
/// out. The rest are still validated unless `settings.toml` or
/// `groups.toml` is among the unreadable, since every reference into them
/// would be an error of its own.
pub fn load<P: AsRef<Path>>(roots: &[P]) -> Result<Config, Errors> {
    Tree::read(roots)
        .validate()
        .map_err(|e| Errors::new(e).expect("a failed load has errors"))
}

/// Validates one file or one tree, for `cabbie check`.
///
/// - A directory is validated as a tree of its own.
/// - A file is `settings.toml` or `groups.toml` by name, or a keymap or
///   modmap file by its parent directory (`keymaps/` or `modmaps/`). Its
///   tree root is the directory holding `settings.toml`, `keymaps/` and so
///   on. If that root is one of `roots`, the file is checked in the merged
///   tree, in place of whatever file of that name would otherwise win, so a
///   shipped file is checked even when a user file shadows it. Otherwise it
///   is checked in its own root's tree. Either way, its references to
///   groups and states resolve against that tree's `groups.toml` and
///   `settings.toml`, and only errors in the file itself, or in those two
///   files, are reported.
pub fn check<P: AsRef<Path>>(path: &Path, roots: &[P]) -> Result<(), Errors> {
    let meta = fs::metadata(path).map_err(|e| single(path, io_reason(&e)))?;
    if meta.is_dir() {
        return load(&[path]).map(drop);
    }
    let (root, slot) = file_slot(path)?;
    let same = |r: &Path| same_dir(r, &root);
    let mut tree = if roots.iter().any(|r| same(r.as_ref())) {
        Tree::read(roots)
    } else {
        Tree::read(&[&root])
    };
    tree.place(slot, path.to_path_buf());
    match tree.validate() {
        Ok(_) => Ok(()),
        Err(errors) => {
            let mine = errors
                .into_iter()
                .filter(|e| e.path() == path || tree.is_context(e.path()));
            Errors::new(mine.collect()).map_or(Ok(()), Err)
        }
    }
}

/// Which slot of a tree a single file fills.
enum Slot {
    Settings,
    Groups,
    Modmap(OsString),
    Keymap(OsString),
}

fn file_slot(path: &Path) -> Result<(PathBuf, Slot), Errors> {
    let name = path.file_name().unwrap_or_default();
    let parent = path.parent().unwrap_or(Path::new(""));
    let dir = |p: &Path| {
        if p.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            p.to_path_buf()
        }
    };
    if name == SETTINGS_FILE {
        return Ok((dir(parent), Slot::Settings));
    }
    if name == GROUPS_FILE {
        return Ok((dir(parent), Slot::Groups));
    }
    let root = parent.parent().unwrap_or(Path::new(""));
    match parent.file_name() {
        Some(d) if d == KEYMAPS_DIR => Ok((dir(root), Slot::Keymap(name.to_owned()))),
        Some(d) if d == MODMAPS_DIR => Ok((dir(root), Slot::Modmap(name.to_owned()))),
        _ => Err(single(
            path,
            "not a config file: expected settings.toml, groups.toml, or a file in keymaps/ or modmaps/",
        )),
    }
}

/// Whether two directories are the same, comparing canonical paths when
/// both exist. An empty path is the current directory.
fn same_dir(a: &Path, b: &Path) -> bool {
    let canon = |p: &Path| {
        let p = if p.as_os_str().is_empty() {
            Path::new(".")
        } else {
            p
        };
        fs::canonicalize(p).ok()
    };
    match (canon(a), canon(b)) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}

/// The winning path for each file of a merged tree.
#[derive(Default)]
struct Tree {
    settings: Option<PathBuf>,
    groups: Option<PathBuf>,
    modmaps: BTreeMap<OsString, PathBuf>,
    keymaps: BTreeMap<OsString, PathBuf>,
    errors: Vec<Error>,
}

impl Tree {
    fn read<P: AsRef<Path>>(roots: &[P]) -> Tree {
        let mut tree = Tree::default();
        for root in roots {
            tree.scan(root.as_ref());
        }
        tree
    }

    fn scan(&mut self, root: &Path) {
        match fs::metadata(root) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return,
            Err(e) => return self.errors.push(Error::file(root, io_reason(&e))),
            Ok(m) if !m.is_dir() => {
                return self
                    .errors
                    .push(Error::file(root, "a config tree must be a directory"));
            }
            Ok(_) => {}
        }
        for (name, slot) in [
            (SETTINGS_FILE, &mut self.settings),
            (GROUPS_FILE, &mut self.groups),
        ] {
            let path = root.join(name);
            match fs::symlink_metadata(&path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                _ => *slot = Some(path),
            }
        }
        for (dir, files) in [
            (MODMAPS_DIR, &mut self.modmaps),
            (KEYMAPS_DIR, &mut self.keymaps),
        ] {
            let dir = root.join(dir);
            match fs::read_dir(&dir) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => self.errors.push(Error::file(&dir, io_reason(&e))),
                Ok(entries) => {
                    for entry in entries {
                        match entry {
                            Ok(entry) => {
                                let name = entry.file_name();
                                if is_config_name(&name) {
                                    files.insert(name, entry.path());
                                }
                            }
                            Err(e) => self.errors.push(Error::file(&dir, io_reason(&e))),
                        }
                    }
                }
            }
        }
    }

    fn place(&mut self, slot: Slot, path: PathBuf) {
        match slot {
            Slot::Settings => self.settings = Some(path),
            Slot::Groups => self.groups = Some(path),
            Slot::Modmap(name) => {
                self.modmaps.insert(name, path);
            }
            Slot::Keymap(name) => {
                self.keymaps.insert(name, path);
            }
        }
    }

    /// Whether `path` is the tree's `settings.toml` or `groups.toml`.
    fn is_context(&self, path: &Path) -> bool {
        [&self.settings, &self.groups]
            .iter()
            .any(|p| p.as_deref() == Some(path))
    }

    /// Reads every winning file and validates the result. On failure the
    /// errors are never empty: read errors, then validation errors.
    fn validate(&self) -> Result<Config, Vec<Error>> {
        let mut errors: Vec<Error> = self.errors.clone();
        let mut read = |p: &PathBuf| match read_source(p) {
            Ok(s) => Some(s),
            Err(e) => {
                errors.push(e);
                None
            }
        };
        let settings = self.settings.as_ref().map(&mut read);
        let groups = self.groups.as_ref().map(&mut read);
        let modmaps: Vec<_> = self.modmaps.values().filter_map(&mut read).collect();
        let keymaps: Vec<_> = self.keymaps.values().filter_map(&mut read).collect();
        // An unreadable settings.toml or groups.toml always leaves a read
        // error behind, so skipping validation never returns no errors.
        if matches!(settings, Some(None)) || matches!(groups, Some(None)) {
            return Err(errors);
        }
        let sources = Sources {
            settings: settings.flatten(),
            groups: groups.flatten(),
            modmaps,
            keymaps,
        };
        match Config::from_sources(&sources) {
            Ok(config) if errors.is_empty() => Ok(config),
            Ok(_) => Err(errors),
            Err(e) => {
                errors.extend(e.into_vec());
                Err(errors)
            }
        }
    }
}

fn is_config_name(name: &OsString) -> bool {
    let name = name.to_string_lossy();
    !name.starts_with('.') && name.ends_with(".toml")
}

fn read_source(path: &Path) -> Result<Source, Error> {
    let bytes = fs::read(path).map_err(|e| Error::file(path, io_reason(&e)))?;
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Source::new(path, text)),
        Err(e) => {
            let valid = e.utf8_error().valid_up_to();
            let prefix = std::str::from_utf8(&e.as_bytes()[..valid]).expect("valid prefix");
            let at = Location::of(prefix, valid);
            Err(Error::located(path, at, "not valid UTF-8"))
        }
    }
}

fn io_reason(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "no such file or directory".into(),
        io::ErrorKind::PermissionDenied => "permission denied".into(),
        io::ErrorKind::IsADirectory => "is a directory, not a file".into(),
        _ => e.to_string(),
    }
}

fn single(path: &Path, reason: impl Into<String>) -> Errors {
    Errors::new(vec![Error::file(path, reason)]).expect("one error")
}
