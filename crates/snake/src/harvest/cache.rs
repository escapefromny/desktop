//! Drafts cached per binary identity under `<cache dir>/harvest/`.
//!
//! A cache file holds a format version and the draft, whose identity (and
//! the identities of the libraries and bundles it read) must still match
//! the files on disk. Anything unreadable, corrupt or stale is a miss, and
//! the next store overwrites it.
//!
//! What validity covers: the binary (path, mtime, size, build-id) and
//! every library and bundle that was read. What it does not cover: where
//! the harvester looked and found nothing. A bundle newly installed into
//! `<data_dir>/<app>/`, a changed `XDG_DATA_DIRS`, library search path or
//! `PATH`, a library that would now resolve earlier in the search path,
//! or a library that was skipped because it had no `.gresource` section
//! and has gained one: each of these is seen only when the binary or a
//! file that was read changes (a package update normally changes the
//! binary), or with `snake dump --no-cache`. Recording every probed path
//! would cover them, at the cost of a stat per probe on every cache load;
//! packaged apps do not need it, so this is documented instead.

use super::elf::{self, FileSource};
use super::model::{AppDraft, BinaryIdentity};
use serde::{Deserialize, Serialize};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Bump when the draft format or the harvest's behaviour changes.
pub const CACHE_VERSION: u32 = 5;

#[derive(Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    app_id: Option<String>,
    draft: AppDraft,
}

/// `$XDG_CACHE_HOME/escapefromny`, else `~/.cache/escapefromny`.
pub fn default_cache_dir(xdg_cache_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    match xdg_cache_home.filter(|s| s.starts_with('/')) {
        Some(x) => Some(PathBuf::from(x).join("escapefromny")),
        None => home.filter(|h| !h.is_empty()).map(|h| PathBuf::from(h).join(".cache/escapefromny")),
    }
}

/// The identity of a file now: path, mtime, size and ELF build-id.
pub fn identify(path: &Path) -> std::io::Result<BinaryIdentity> {
    let meta = std::fs::metadata(path)?;
    let build_id = FileSource::open(path)
        .ok()
        .and_then(|src| elf::sections(&src).ok().and_then(|secs| elf::build_id(&src, &secs)));
    Ok(BinaryIdentity {
        path: path.to_path_buf(),
        mtime_secs: meta.mtime(),
        mtime_nanos: meta.mtime_nsec(),
        size: meta.len(),
        build_id,
    })
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

/// The cache file for a binary (and app id, which affects the harvest).
pub fn cache_path(dir: &Path, binary: &Path, app_id: Option<&str>) -> PathBuf {
    let key = format!("{}\0{}", binary.display(), app_id.unwrap_or(""));
    let readable: String = binary
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    let readable = readable.trim_start_matches('_');
    let readable = &readable[readable.len().saturating_sub(60)..];
    dir.join("harvest").join(format!("{readable}-{:016x}.json", fnv1a(key.as_bytes())))
}

/// A cached draft for `identity`, if one is present, intact and current.
pub fn load(dir: &Path, identity: &BinaryIdentity, app_id: Option<&str>) -> Option<AppDraft> {
    let text = std::fs::read_to_string(cache_path(dir, &identity.path, app_id)).ok()?;
    let file: CacheFile = serde_json::from_str(&text).ok()?;
    if file.version != CACHE_VERSION || file.app_id.as_deref() != app_id || &file.draft.identity != identity {
        return None;
    }
    let deps_current = file.draft.dependencies.iter().all(|d| identify(&d.path).ok().as_ref() == Some(d));
    deps_current.then_some(file.draft)
}

/// A temp file name beside `path`, unique per process (pid) and per call
/// (a counter), so concurrent stores in one process never share one.
pub fn temp_path(path: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    path.with_file_name(format!(".{name}.{}.{n}.tmp", std::process::id()))
}

/// Write a draft, replacing any previous file atomically.
pub fn store(dir: &Path, draft: &AppDraft, app_id: Option<&str>) -> std::io::Result<PathBuf> {
    let path = cache_path(dir, &draft.identity.path, app_id);
    let parent = path.parent().expect("cache path has a parent");
    std::fs::create_dir_all(parent)?;
    let body = serde_json::to_string(&CacheFile { version: CACHE_VERSION, app_id: app_id.map(String::from), draft: draft.clone() })
        .map_err(std::io::Error::other)?;
    let tmp = temp_path(&path);
    std::fs::write(&tmp, body)?;
    std::fs::rename(&tmp, &path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(path)
}
