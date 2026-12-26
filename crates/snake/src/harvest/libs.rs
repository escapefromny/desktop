//! App-private shared libraries: the `DT_NEEDED` entries of a binary that
//! are not toolkit or system libraries (Papers keeps UI in `libppsview`).
//! Toolkit libraries (GTK, libadwaita, GtkSourceView...) carry their own
//! `.ui` menus, which must never be mistaken for the app's: they are
//! skipped by name. Of the rest, only libraries with a `.gresource*`
//! section are kept (a cheap check of the section names), and those found
//! through the runpath or under a directory named after the app come first.

use super::elf::{self, FileSource};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Libraries kept per app, at most; libraries opened while looking for
/// them; and how deep through their own deps.
pub const MAX_LIBS: usize = 32;
pub const MAX_VISITED: usize = 128;
const MAX_DEPTH: usize = 3;

/// Exact library stems (the name before `.so`) that are system libraries.
const SYSTEM_STEMS: &[&str] = &[
    "libc", "libm", "libdl", "librt", "libpthread", "libutil", "libz", "libgcc_s", "libstdc++",
    "libresolv", "libcrypt", "libffi", "libuuid", "libblkid", "libmount", "libbz2", "liblzma",
];

/// Name prefixes of toolkit and desktop libraries shared between apps.
const SYSTEM_PREFIXES: &[&str] = &[
    "ld-linux", "libgtk", "libgdk", "libgsk", "libadwaita", "libhandy", "libglib", "libgio",
    "libgobject", "libgmodule", "libgthread", "libgirepository", "libgtksourceview", "libpango",
    "libcairo", "libharfbuzz", "libfontconfig", "libfreetype", "libgraphene", "libepoxy", "libX",
    "libxkb", "libwayland", "libvulkan", "libGL", "libEGL", "libdrm", "libgbm", "libspelling",
    "libgweather", "libglycin", "libportal", "libsoup", "libjson-glib", "libxml2", "libxslt",
    "libicu", "libssl", "libcrypto", "libgnutls", "libnettle", "libgcrypt", "libgpg", "libsecret",
    "libgst", "libpanel", "libdex", "libeditorconfig", "libenchant", "libtracker", "libtinysparql",
    "libgnome-", "libunity", "libdbusmenu", "libdbus", "libselinux", "libsystemd", "libudev",
    "libgudev", "libseccomp", "liblcms2", "libwebkit", "libjavascriptcore", "libvte", "libpoppler",
    "libexif", "libexempi", "libgexiv2", "libarchive", "libpolkit", "libnm", "libupower",
    "libcolord", "libpulse", "libpipewire", "libasound", "libatk", "libatspi", "libgcr", "libgck",
    "libgoa", "libedataserver", "libebook", "libecal", "libcamel", "libgeoclue", "libgeocode",
    "libshumate", "libsqlite3", "libpng", "libjpeg", "libtiff", "libwebp", "librsvg", "libheif",
    "libavif", "libgee", "libpeas", "libgsound", "libcanberra", "libnotify", "libsysprof",
    "libpcre", "libzstd", "libcurl", "libmanette", "libgsf", "libyaml", "libgjs", "libmozjs",
    "libpython", "libcloudproviders", "libmalcontent", "libflatpak", "libostree", "libappstream",
    "libibus",
];

/// True for libraries that are not the app's own.
pub fn is_system_lib(name: &str) -> bool {
    let base = name.rsplit('/').next().unwrap_or(name);
    let stem = base.split(".so").next().unwrap_or(base);
    SYSTEM_STEMS.contains(&stem) || SYSTEM_PREFIXES.iter().any(|p| stem.starts_with(p))
}

/// The usual library directories for this machine's architecture.
pub fn default_lib_dirs() -> Vec<PathBuf> {
    let triplet = format!("{}-linux-gnu", std::env::consts::ARCH);
    [
        format!("/usr/local/lib/{triplet}"),
        format!("/lib/{triplet}"),
        format!("/usr/lib/{triplet}"),
        "/usr/local/lib".into(),
        "/lib64".into(),
        "/usr/lib64".into(),
        "/lib".into(),
        "/usr/lib".into(),
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

/// Find `name` in the runpath (with `$ORIGIN` expanded), then `lib_dirs`.
pub fn resolve(name: &str, runpath: &[String], origin: &Path, lib_dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return p.is_file().then_some(p);
    }
    let origin = origin.to_string_lossy();
    let expanded = runpath.iter().map(|d| PathBuf::from(d.replace("${ORIGIN}", &origin).replace("$ORIGIN", &origin)));
    expanded.chain(lib_dirs.iter().cloned()).map(|d| d.join(name)).find(|p| p.is_file())
}

/// App-private libraries of `binary` that carry a `.gresource*` section:
/// breadth first through private libraries, at most [`MAX_VISITED`]
/// opened and [`MAX_LIBS`] kept. Libraries under a directory named like
/// the binary or `app_id`, and the binary's own deps found through its
/// runpath (not a generic `lib_dirs` entry), come first. `needed` and
/// `runpath` are the binary's own dynamic entries.
pub fn private_libs(
    binary: &Path,
    app_id: Option<&str>,
    needed: &[String],
    runpath: &[String],
    lib_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    let app_names: Vec<&str> = binary.file_name().and_then(|n| n.to_str()).into_iter().chain(app_id).collect();
    let preferred = |p: &Path, depth: usize| {
        let generic = p.parent().is_some_and(|d| lib_dirs.iter().any(|l| l == d));
        let app_dir = p.parent().into_iter().flat_map(Path::components).any(|c| app_names.iter().any(|n| c.as_os_str() == *n));
        app_dir || (depth == 0 && !generic)
    };
    let mut kept: Vec<(bool, PathBuf)> = Vec::new();
    let mut visited = 0usize;
    let mut seen: HashSet<String> = HashSet::new();
    let mut level: Vec<(PathBuf, Vec<String>, Vec<String>)> =
        vec![(binary.to_path_buf(), needed.to_vec(), runpath.to_vec())];
    for depth in 0..MAX_DEPTH {
        let mut next = Vec::new();
        for (from, needed, runpath) in &level {
            let origin = from.parent().unwrap_or(Path::new("/"));
            for name in needed {
                if is_system_lib(name) || visited >= MAX_VISITED || !seen.insert(name.clone()) {
                    continue;
                }
                let Some(path) = resolve(name, runpath, origin, lib_dirs) else { continue };
                visited += 1;
                let Ok(src) = FileSource::open(&path) else { continue };
                let Ok(secs) = elf::sections(&src) else { continue };
                let (n, r) = elf::dynamic_deps(&src, &secs);
                next.push((path.clone(), n, r));
                if secs.iter().any(|s| s.name.starts_with(".gresource")) {
                    kept.push((preferred(&path, depth), path));
                }
            }
        }
        level = next;
    }
    kept.sort_by_key(|(first, _)| !*first); // stable: breadth-first order within each group
    kept.into_iter().take(MAX_LIBS).map(|(_, p)| p).collect()
}
