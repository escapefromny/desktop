//! Find every GtkBuilder document an app binary carries (P0.4's algorithm):
//! ELF `.gresource*` sections (also in app-private libraries), GVDB blobs
//! embedded at any alignment, external `.gresource` files the binary names
//! or ships beside it, and inline `<interface>` XML.

use super::elf::{self, ByteSource, FileSource};
use super::external;
use super::gresource;
use super::gvdb::{self, Gvdb};
use super::inline::scan_inline;
use super::libs;
use super::model::{Provenance, ResourceOrigin};
use memchr::memmem;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Largest inline document or external bundle accepted.
pub const MAX_INLINE: usize = 1024 * 1024;
/// Most decoded document bytes one harvest keeps, and one bundle may add.
/// Real apps stay far below (Files: 63 resources, under 2 MB in all).
pub const MAX_DECODED_TOTAL: usize = 32 * 1024 * 1024;
pub const MAX_DECODED_BUNDLE: usize = gresource::MAX_ENTRY_SIZE;
/// Most documents one harvest keeps.
pub const MAX_DOCS: usize = 1024;
/// Most embedded GVDB candidates (hits with a plausible header) walked
/// per binary; real binaries embed a few bundles at most.
pub const MAX_BLOB_CANDIDATES: usize = 64;
/// Most warnings kept; later ones are only counted.
pub const MAX_WARNINGS: usize = 256;
/// Most decode work one harvest may spend on bundle entries, kept or
/// not. Each attempt is charged its declared size plus its input bytes
/// before it runs, so entries that fail (bad zlib, a wrong length, not
/// UTF-8) are paid for too.
pub const MAX_DECODE_WORK: usize = 2 * MAX_DECODED_TOTAL;
/// Most `.gresource*` sections read per file (most have one; Settings
/// links one per panel, 26, and gnome-initial-setup 17).
pub const MAX_SECTIONS_PER_FILE: usize = 64;
/// Most `.gresource*` section bytes one harvest reads or opens.
pub const MAX_SECTION_BYTES: u64 = 256 * 1024 * 1024;
/// Most entry-name bytes one harvest builds (one bundle of the most
/// entries with the longest keys). Real bundles use a few KiB.
pub const MAX_NAME_BYTES: usize = gvdb::MAX_ENTRIES * gvdb::MAX_KEY_LEN;

/// One `.ui` document and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct UiDoc {
    pub provenance: Provenance,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct ScanResult {
    pub docs: Vec<UiDoc>,
    pub warnings: Vec<String>,
    pub build_id: Option<String>,
    /// The binary's `DT_NEEDED` libraries.
    pub needed: Vec<String>,
    /// Files other than the binary that were read (libraries, bundles).
    pub files: Vec<PathBuf>,
    /// Bytes of document text kept in `docs`.
    pub decoded_bytes: usize,
    /// Decode work charged so far (see [`MAX_DECODE_WORK`]).
    pub decode_work: usize,
    /// `.gresource*` section bytes charged so far.
    pub section_bytes: u64,
    /// Entry-name bytes built so far (see [`MAX_NAME_BYTES`]).
    pub name_bytes: usize,
    dropped_warnings: usize,
}

impl ScanResult {
    /// Record a warning, up to [`MAX_WARNINGS`]. The text is only built
    /// while there is room; later warnings are only counted.
    pub fn warn(&mut self, w: impl FnOnce() -> String) {
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(w());
        } else {
            self.dropped_warnings += 1;
        }
    }

    /// Why a document of `size` bytes cannot be kept, if it cannot.
    pub(super) fn no_room(&self, size: usize, bundle_bytes: usize) -> Option<String> {
        if self.docs.len() >= MAX_DOCS {
            Some(format!("over {MAX_DOCS} documents"))
        } else if self.decoded_bytes.saturating_add(size) > MAX_DECODED_TOTAL {
            Some(format!("{size} bytes would pass the {MAX_DECODED_TOTAL}-byte harvest limit"))
        } else if bundle_bytes.saturating_add(size) > MAX_DECODED_BUNDLE {
            Some(format!("{size} bytes would pass the {MAX_DECODED_BUNDLE}-byte bundle limit"))
        } else {
            None
        }
    }

    pub(super) fn keep(&mut self, doc: UiDoc) {
        self.decoded_bytes += doc.text.len();
        self.docs.push(doc);
    }
}

/// Where to look besides the binary itself.
#[derive(Debug, Clone, Default)]
pub struct ScanDirs {
    /// Library directories for `DT_NEEDED` lookups.
    pub lib_dirs: Vec<PathBuf>,
    /// XDG data directories for the `<dir>/<name>/*.gresource` fallback.
    pub data_dirs: Vec<PathBuf>,
}

/// Scan the binary at `path`, whose bytes are `data`.
pub fn scan(path: &Path, data: &[u8], app_id: Option<&str>, dirs: &ScanDirs) -> ScanResult {
    let mut r = ScanResult::default();
    let mut covered: Vec<(usize, usize)> = Vec::new();
    let src: &dyn ByteSource = &data;
    if let Ok(secs) = elf::sections(src) {
        r.build_id = elf::build_id(src, &secs);
        scan_sections(path, src, &secs, &mut r, Some(&mut covered));
        let (needed, runpath) = elf::dynamic_deps(src, &secs);
        r.needed = needed.clone();
        for lib in libs::private_libs(path, app_id, &needed, &runpath, &dirs.lib_dirs) {
            r.files.push(lib.clone());
            match FileSource::open(&lib) {
                Ok(src) => match elf::sections(&src) {
                    Ok(secs) => scan_sections(&lib, &src, &secs, &mut r, None),
                    Err(e) => r.warn(|| format!("{}: {}", lib.display(), e.0)),
                },
                Err(e) => r.warn(|| format!("{}: {e}", lib.display())),
            }
        }
    }
    scan_blobs(path, data, &mut covered, &mut r);
    let bundles = external::bundles(path, data, app_id, &dirs.data_dirs);
    if bundles.len() > external::MAX_BUNDLES {
        r.warn(|| format!("{} external bundles found, only the first {} read", bundles.len(), external::MAX_BUNDLES));
    }
    for file in bundles.into_iter().take(external::MAX_BUNDLES) {
        r.files.push(file.clone());
        external::scan_file(&file, &mut r);
    }
    scan_inline(path, data, &covered, &mut r);
    if r.dropped_warnings > 0 {
        r.warnings.push(format!("{} more warnings not shown", r.dropped_warnings));
    }
    r
}

fn scan_sections(
    file: &Path,
    src: &dyn ByteSource,
    secs: &[elf::Section],
    r: &mut ScanResult,
    mut covered: Option<&mut Vec<(usize, usize)>>,
) {
    // Sections read, or skipped by a cap, are covered so the blob scan
    // does not decode them anyway; one that fails to open is not.
    let mut cover = |s: &elf::Section| {
        if let Some(c) = covered.as_deref_mut() {
            c.push((s.offset as usize, s.offset.saturating_add(s.size) as usize));
        }
    };
    let mut seen = HashSet::new();
    let mut capped = false;
    for s in secs.iter().filter(|s| s.name.starts_with(".gresource")) {
        if capped {
            cover(s);
            continue;
        }
        // Sections with one offset and size hold the same bytes: read them
        // once. A section is opened as exactly its own bytes, so one that
        // shares only the offset (an empty or short one) is read on its own
        // and cannot hide the bundle behind it.
        if !seen.insert((s.offset, s.size)) {
            r.warn(|| format!("{} {}: same offset and size as an earlier section, skipped", file.display(), s.name));
            continue;
        }
        if seen.len() > MAX_SECTIONS_PER_FILE {
            r.warn(|| format!("{}: over {MAX_SECTIONS_PER_FILE} .gresource sections, the rest not read", file.display()));
            capped = true;
            cover(s);
            continue;
        }
        if r.section_bytes.saturating_add(s.size) > MAX_SECTION_BYTES {
            r.warn(|| format!("{} {}: skipped, over {MAX_SECTION_BYTES} section bytes in this harvest", file.display(), s.name));
            cover(s);
            continue;
        }
        r.section_bytes += s.size;
        let Some(bytes) = elf::section_data(src, s) else { continue };
        match Gvdb::open(&bytes) {
            Ok(db) => {
                let section = s.name.clone();
                add_bundle(&db, file, |resource| ResourceOrigin::ElfSection { section: section.clone(), resource }, r);
                cover(s);
            }
            Err(e) => r.warn(|| format!("{} {}: {e}", file.display(), s.name)),
        }
    }
}

/// Decode every `.ui` entry of a bundle into `r.docs`.
pub(super) fn add_bundle(db: &Gvdb<'_>, file: &Path, origin: impl Fn(String) -> ResourceOrigin, r: &mut ScanResult) {
    // Entries looked at and rejected are reported apart from those never
    // looked at: a rejected name may have been charged, but it did not
    // run past the limit.
    let (entries, unread) = db.entries_within(&mut r.name_bytes, MAX_NAME_BYTES);
    let rejected = db.value_items() - unread - entries.len();
    if rejected > 0 {
        r.warn(|| format!("{}: {rejected} entries skipped (a key too long, too deep, cyclic or not UTF-8)", file.display()));
    }
    if unread > 0 && r.name_bytes >= MAX_NAME_BYTES {
        r.warn(|| format!("{}: {unread} entries not read, past the {MAX_NAME_BYTES}-byte harvest name limit", file.display()));
    } else if unread > 0 {
        r.warn(|| format!("{}: {unread} entries not read, past {} entries", file.display(), gvdb::MAX_ENTRIES));
    }
    let mut bundle_bytes = 0usize;
    let mut decoded: HashSet<usize> = HashSet::new();
    for (name, value) in entries {
        if !name.ends_with(".ui") {
            continue;
        }
        // Items may share one value: decode (and keep) each once. Ranges
        // with one start share the header and data (zlib ignores bytes
        // after its stream), so they decode alike: key on the start.
        if !decoded.insert(value.as_ptr() as usize) {
            r.warn(|| format!("{} {name}: same data as an earlier entry, skipped", file.display()));
            continue;
        }
        let size = match gresource::declared_size(value) {
            Ok(size) => size,
            Err(e) => {
                r.warn(|| format!("{} {name}: {}", file.display(), e.0));
                continue;
            }
        };
        let cost = size.saturating_add(value.len());
        let why = r.no_room(size, bundle_bytes).or_else(|| {
            (r.decode_work.saturating_add(cost) > MAX_DECODE_WORK)
                .then(|| format!("decoding would pass the {MAX_DECODE_WORK}-byte harvest decode limit"))
        });
        if let Some(why) = why {
            r.warn(|| format!("{} {name}: skipped, {why}", file.display()));
            continue;
        }
        // Charge the attempt before it runs, whether or not it succeeds.
        bundle_bytes += size;
        r.decode_work += cost;
        let text = gresource::decode_value(value)
            .map_err(|e| e.0)
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "not UTF-8".to_string()));
        match text {
            Ok(text) => {
                r.keep(UiDoc { provenance: Provenance { file: file.to_path_buf(), origin: origin(name) }, text });
            }
            Err(e) => r.warn(|| format!("{} {name}: {e}", file.display())),
        }
    }
}

pub(super) fn inside(covered: &[(usize, usize)], at: usize) -> bool {
    covered.iter().any(|(s, e)| at >= *s && at < *e)
}

/// GVDB blobs at any alignment, validated by the pointer walk.
fn scan_blobs(file: &Path, data: &[u8], covered: &mut Vec<(usize, usize)>, r: &mut ScanResult) {
    let mut tried = 0usize;
    for at in memmem::find_iter(data, gvdb::MAGIC) {
        if inside(covered, at) || !Gvdb::has_header(&data[at..]) {
            continue;
        }
        tried += 1;
        if tried > MAX_BLOB_CANDIDATES {
            r.warn(|| format!("{}: over {MAX_BLOB_CANDIDATES} GVDB headers, the rest not tried", file.display()));
            break;
        }
        if let Ok(db) = Gvdb::open(&data[at..]) {
            add_bundle(&db, file, |resource| ResourceOrigin::EmbeddedBlob { offset: at as u64, resource }, r);
            covered.push((at, at + db.len()));
        }
    }
}
