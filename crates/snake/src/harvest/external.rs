//! External `.gresource` bundles: absolute paths the binary names, and
//! `<data_dir>/<binary name|app id>/*.gresource` beside it.

use super::gvdb::Gvdb;
use super::model::ResourceOrigin;
use super::scan::{add_bundle, ScanResult};
use memchr::memmem;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MAX_EXTERNAL: u64 = 64 * 1024 * 1024;
/// Most bundles read per harvest (apps ship one or two), and most path
/// names taken from the binary or one directory listing.
pub const MAX_BUNDLES: usize = 16;
pub const MAX_CANDIDATES: usize = 256;
/// Most entries examined per directory listing (real ones hold under 30).
pub const MAX_LISTED: usize = 4096;

fn is_path_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'/' | b'-' | b'+')
}

/// Absolute `.gresource` paths named in `data`.
pub fn gresource_paths(data: &[u8]) -> Vec<PathBuf> {
    const SUFFIX: &[u8] = b".gresource";
    let mut out = BTreeSet::new();
    for at in memmem::find_iter(data, SUFFIX) {
        if out.len() >= MAX_CANDIDATES {
            break;
        }
        let end = at + SUFFIX.len();
        if data.get(end).is_some_and(|b| is_path_byte(*b)) {
            continue;
        }
        let mut start = at;
        while start > 0 && at - start < 4096 && is_path_byte(data[start - 1]) {
            start -= 1;
        }
        if data[start] == b'/' && end - start > SUFFIX.len() + 1 {
            out.insert(PathBuf::from(String::from_utf8_lossy(&data[start..end]).into_owned()));
        }
    }
    out.into_iter().collect()
}

/// Named paths that exist, then `<data_dir>/<binary name|app id>/*.gresource`.
pub fn bundles(path: &Path, data: &[u8], app_id: Option<&str>, data_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = gresource_paths(data).into_iter().filter(|p| p.is_file()).collect();
    let mut names: Vec<&str> = Vec::new();
    if let Some(n) = path.file_name().and_then(|n| n.to_str()) {
        names.push(n);
    }
    if let Some(id) = app_id {
        names.push(id);
    }
    for dir in data_dirs {
        for name in &names {
            let Ok(rd) = std::fs::read_dir(dir.join(name)) else { continue };
            // Filter by name, then sort, then cap: which bundles are kept
            // does not depend on readdir order (up to MAX_LISTED entries).
            let mut found: Vec<PathBuf> = rd
                .take(MAX_LISTED)
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "gresource"))
                .collect();
            found.sort();
            out.extend(found.into_iter().filter(|p| p.is_file()).take(MAX_CANDIDATES));
        }
    }
    let mut seen = BTreeSet::new();
    out.retain(|p| seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())));
    out
}

pub fn scan_file(file: &Path, r: &mut ScanResult) {
    let data = match std::fs::metadata(file) {
        Ok(m) if m.len() > MAX_EXTERNAL => return r.warn(|| format!("{}: too large", file.display())),
        Ok(_) => std::fs::read(file),
        Err(e) => Err(e),
    };
    match data {
        Ok(data) => match Gvdb::open(&data) {
            Ok(db) => add_bundle(&db, file, |resource| ResourceOrigin::ExternalFile { resource }, r),
            Err(e) => r.warn(|| format!("{}: {e}", file.display())),
        },
        Err(e) => r.warn(|| format!("{}: {e}", file.display())),
    }
}
