//! Tests for the app name (B1-15). Expected values for GLib's and glibc's
//! behaviour were taken from GLib 2 (python-gi `GLib.KeyFile`,
//! `GLib.get_language_names`) and glibc's `gettext` on Ubuntu 26.04.

mod keyfile;
mod language;
mod lookup;
mod lookup_files;
mod mo;

use std::fs;
use std::path::{Path, PathBuf};

use super::{LocaleVars, NameEnv};

/// Locale variables from `(name, value)` pairs.
fn vars(pairs: &[(&str, &str)]) -> LocaleVars {
    let get = |k: &str| {
        pairs
            .iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v.to_string())
    };
    LocaleVars {
        language: get("LANGUAGE"),
        lc_all: get("LC_ALL"),
        lc_messages: get("LC_MESSAGES"),
        lang: get("LANG"),
    }
}

/// A name environment over the data directories `data`, with no alias
/// file and the catalog directories `locale_dirs`.
fn name_env(data: &[PathBuf], locale: &[(&str, &str)], locale_dirs: &[PathBuf]) -> NameEnv {
    NameEnv::new(
        data,
        &vars(locale),
        Path::new("/nonexistent/locale.alias"),
        locale_dirs.to_vec(),
    )
}

/// Writes `text` to `dir/rel`, creating its parents.
fn put(dir: &Path, rel: &str, text: &[u8]) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A little-endian (or big-endian) `.mo` catalog of `pairs`.
fn mo_bytes(pairs: &[(&[u8], &[u8])], big_endian: bool) -> Vec<u8> {
    let w = |v: u32| {
        if big_endian {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let n = pairs.len() as u32;
    let (orig_at, trans_at) = (28u32, 28 + 8 * n);
    let mut strings_at = 28 + 16 * n;
    let mut head = Vec::new();
    for v in [0x9504_12de, 0, n, orig_at, trans_at, 0, 0] {
        head.extend(w(v));
    }
    let (mut orig, mut trans, mut body) = (Vec::new(), Vec::new(), Vec::new());
    for (table, pick) in [(&mut orig, 0), (&mut trans, 1)] {
        for p in pairs {
            let s = if pick == 0 { p.0 } else { p.1 };
            table.extend(w(s.len() as u32));
            table.extend(w(strings_at));
            body.extend(s);
            body.push(0);
            strings_at += s.len() as u32 + 1;
        }
    }
    [head, orig, trans, body].concat()
}
