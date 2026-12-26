//! `cabbie check [path]`: validates the config and prints every error.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Checks the merged `roots` (no `path`), or `path` (a tree directory or
/// one file, see [`cabbie_config::check`]). On success prints `ok` and
/// returns 0; otherwise prints each error as `file:line:col: reason` to
/// `err` and returns [`crate::EXIT_FAILURE`].
pub fn run(
    path: Option<&Path>,
    roots: &[PathBuf],
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    let result = match path {
        None => cabbie_config::load(roots).map(drop),
        Some(path) => cabbie_config::check(path, roots),
    };
    match result {
        Ok(()) => {
            let _ = writeln!(out, "ok");
            0
        }
        Err(errors) => {
            for e in errors.iter() {
                let _ = writeln!(err, "{e}");
            }
            crate::EXIT_FAILURE
        }
    }
}
