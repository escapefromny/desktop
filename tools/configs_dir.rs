//! Where tests and tools find the data repo (configs): the directory
//! `$EFNY_CONFIGS_DIR` names, else `configs` beside the code repo's root
//! (`<root>/../configs`).
//!
//! Each crate's tests include this file by path
//! (`#[path = ".../tools/configs_dir.rs"] mod configs_dir;`), so every
//! crate finds the data the same way. A test that needs the data and cannot
//! find it fails with a message naming the variable; it never skips.
#![allow(dead_code)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable naming the data repo's checkout.
pub const VAR: &str = "EFNY_CONFIGS_DIR";

/// The code repo's root: two levels above the including crate
/// (`crates/<name>`).
pub fn code_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(2)
        .unwrap_or(manifest)
        .to_path_buf()
}

/// The data repo when [`VAR`] is unset: `configs` beside `code_root`.
pub fn default_dir(code_root: &Path) -> PathBuf {
    match code_root.parent() {
        Some(parent) => parent.join("configs"),
        None => code_root.join("configs"),
    }
}

/// The data repo, given [`VAR`]'s value and the code repo's root. It must
/// hold the directory `need` (`keys`, `menus`, ...). The variable, when
/// set, must be an absolute path: tests run from each crate's directory,
/// so a relative one would name a different place for each.
pub fn resolve(value: Option<OsString>, code_root: &Path, need: &str) -> Result<PathBuf, String> {
    let default = default_dir(code_root);
    let dir = match value {
        None => default.clone(),
        Some(v) if v.is_empty() => {
            return Err(format!(
                "{VAR} is set but empty: set it to the configs repo's checkout, or unset it to use {}",
                default.display()
            ));
        }
        Some(v) => {
            let dir = PathBuf::from(v);
            if !dir.is_absolute() {
                return Err(format!("{VAR} must be an absolute path: {}", dir.display()));
            }
            dir
        }
    };
    if dir.join(need).is_dir() {
        return Ok(dir);
    }
    Err(format!(
        "the configs repo is needed, but {} has no {need}/: set {VAR} to its checkout (unset, it is {})",
        dir.display(),
        default.display()
    ))
}

/// The data repo for this process ([`resolve`] with the environment);
/// panics with the reason when it is not there.
pub fn configs_dir(need: &str) -> PathBuf {
    resolve(std::env::var_os(VAR), &code_root(), need).unwrap_or_else(|e| panic!("{e}"))
}
