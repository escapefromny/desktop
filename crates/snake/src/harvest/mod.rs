//! The resource harvester (H1): from an app's `.desktop` file to a draft of
//! the menus its own GtkBuilder `.ui` files define, with accelerators from
//! its shortcuts dialog, cached per binary identity.
//!
//! Public API for menu resolution (M1): [`HarvestEnv`], [`harvest_app`],
//! [`harvest_binary`], and the draft types in [`model`].

pub mod attach;
pub mod bindings;
pub mod builder;
pub mod cache;
pub mod counters;
pub mod desktop;
pub mod dump;
pub mod elf;
pub mod exec;
pub mod external;
pub mod gresource;
pub mod gvdb;
pub mod inline;
pub mod libs;
pub mod model;
pub mod scan;
pub mod shortcuts;
pub mod xml;

// The fixture writers (`tests::support`) serve other modules' tests too.
#[cfg(test)]
pub(crate) mod tests;

pub use model::*;

use std::path::{Path, PathBuf};

/// Where the harvester looks. Every directory is a parameter so tests can
/// point it at fixtures; [`HarvestEnv::from_env`] gives the real ones.
#[derive(Debug, Clone, Default)]
pub struct HarvestEnv {
    /// XDG data directories in precedence order (data home first).
    pub data_dirs: Vec<PathBuf>,
    /// `PATH` entries for resolving `Exec` programs.
    pub path_dirs: Vec<PathBuf>,
    /// Library directories for `DT_NEEDED` lookups.
    pub lib_dirs: Vec<PathBuf>,
    /// Cache directory (`~/.cache/escapefromny`); None disables caching.
    pub cache_dir: Option<PathBuf>,
}

fn split_paths(v: Option<String>) -> Vec<PathBuf> {
    v.unwrap_or_default().split(':').filter(|s| s.starts_with('/')).map(PathBuf::from).collect()
}

/// The search path used when `PATH` is unset or empty, as execvp does.
pub const DEFAULT_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

/// `PATH`'s absolute entries, or [`DEFAULT_PATH`]'s when it is unset or
/// empty (a daemon started with a minimal environment).
pub fn path_dirs(path: Option<String>) -> Vec<PathBuf> {
    split_paths(Some(path.filter(|p| !p.is_empty()).unwrap_or_else(|| DEFAULT_PATH.to_string())))
}

/// The XDG data directories in precedence order: `$XDG_DATA_HOME`
/// (default `~/.local/share`), then `$XDG_DATA_DIRS` (default
/// `/usr/local/share:/usr/share`), per the XDG spec.
pub fn xdg_data_dirs() -> Vec<PathBuf> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let mut data_dirs = Vec::new();
    match var("XDG_DATA_HOME").filter(|v| v.starts_with('/')) {
        Some(d) => data_dirs.push(PathBuf::from(d)),
        None => data_dirs.extend(var("HOME").map(|h| PathBuf::from(h).join(".local/share"))),
    }
    let sys = split_paths(var("XDG_DATA_DIRS"));
    if sys.is_empty() {
        data_dirs.extend(["/usr/local/share", "/usr/share"].map(PathBuf::from));
    } else {
        data_dirs.extend(sys);
    }
    data_dirs
}

impl HarvestEnv {
    /// The process environment's directories (XDG defaults per the spec).
    pub fn from_env() -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let home = var("HOME");
        HarvestEnv {
            data_dirs: xdg_data_dirs(),
            path_dirs: path_dirs(var("PATH")),
            lib_dirs: libs::default_lib_dirs(),
            cache_dir: cache::default_cache_dir(var("XDG_CACHE_HOME").as_deref(), home.as_deref()),
        }
    }

    fn scan_dirs(&self) -> scan::ScanDirs {
        scan::ScanDirs { lib_dirs: self.lib_dirs.clone(), data_dirs: self.data_dirs.clone() }
    }
}

#[derive(Debug)]
pub enum HarvestError {
    DesktopNotFound(String),
    /// The desktop file names no usable binary (missing, flatpak, wrapper...).
    Binary(PathBuf, exec::ExecError),
    Io(PathBuf, String),
}

impl std::fmt::Display for HarvestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HarvestError::DesktopNotFound(q) => write!(f, "no desktop file found for {q:?}"),
            HarvestError::Binary(p, e) => write!(f, "{}: {e}", p.display()),
            HarvestError::Io(p, e) => write!(f, "{}: {e}", p.display()),
        }
    }
}

/// The result of harvesting one app.
#[derive(Debug, Clone)]
pub struct AppHarvest {
    pub desktop: desktop::DesktopEntry,
    pub draft: AppDraft,
    /// True when the draft came from the cache.
    pub cached: bool,
}

/// Harvest the app named by `query` (a desktop file id or path).
pub fn harvest_app(query: &str, env: &HarvestEnv) -> Result<AppHarvest, HarvestError> {
    let path = desktop::find(query, &desktop::application_dirs(&env.data_dirs))
        .ok_or_else(|| HarvestError::DesktopNotFound(query.to_string()))?;
    let text = std::fs::read_to_string(&path).map_err(|e| HarvestError::Io(path.clone(), e.to_string()))?;
    let entry = desktop::parse(&text, &path);
    let binary = exec::find_binary(&entry, &env.path_dirs).map_err(|e| HarvestError::Binary(path.clone(), e))?;
    let (draft, cached) = harvest_binary(&binary, Some(&entry.id), env)?;
    Ok(AppHarvest { desktop: entry, draft, cached })
}

/// Harvest a binary, through the cache when `env.cache_dir` is set.
/// Returns the draft and whether it came from the cache. A failure to
/// write the cache is recorded as a warning, not an error.
pub fn harvest_binary(binary: &Path, app_id: Option<&str>, env: &HarvestEnv) -> Result<(AppDraft, bool), HarvestError> {
    let identity = cache::identify(binary).map_err(|e| HarvestError::Io(binary.to_path_buf(), e.to_string()))?;
    if let Some(dir) = &env.cache_dir {
        if let Some(draft) = cache::load(dir, &identity, app_id) {
            return Ok((draft, true));
        }
    }
    let mut draft = harvest_fresh(binary, app_id, env)?;
    if let Some(dir) = &env.cache_dir {
        if let Err(e) = cache::store(dir, &draft, app_id) {
            draft.warnings.push(format!("cache not written: {e}"));
        }
    }
    Ok((draft, false))
}

/// Largest binary read. The binary is read whole (the blob and inline
/// passes search all of it). GNOME apps' binaries are a few MB (Papers
/// 5.3 MB, Settings 4.3 MB on this machine); the only executables near
/// this size are Chromium and Electron builds, which get curated menus.
pub const MAX_BINARY: u64 = 256 * 1024 * 1024;

/// The file's bytes, or None when it is longer than `max` (checked while
/// reading, so a file that grows meanwhile is caught too).
pub fn read_capped(path: &Path, max: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() > max {
        return Ok(None);
    }
    let mut data = Vec::new();
    file.take(max + 1).read_to_end(&mut data)?;
    Ok((data.len() as u64 <= max).then_some(data))
}

/// Harvest a binary without the cache.
pub fn harvest_fresh(binary: &Path, app_id: Option<&str>, env: &HarvestEnv) -> Result<AppDraft, HarvestError> {
    let io = |e: std::io::Error| HarvestError::Io(binary.to_path_buf(), e.to_string());
    let identity = cache::identify(binary).map_err(io)?;
    let Some(data) = read_capped(binary, MAX_BINARY).map_err(io)? else {
        let mut draft = build_draft(identity, scan::ScanResult::default());
        draft.warnings.push(format!("{}: larger than {} MiB, not scanned", binary.display(), MAX_BINARY >> 20));
        return Ok(draft);
    };
    let result = scan::scan(binary, &data, app_id, &env.scan_dirs());
    let dependencies = result.files.iter().filter_map(|f| cache::identify(f).ok()).collect();
    let mut draft = build_draft(identity, result);
    draft.dependencies = dependencies;
    Ok(draft)
}

/// Parse the scanned documents into a draft: every `<menu>` (marked when
/// a bar shows it), every shortcuts-dialog item, every `GtkShortcut`
/// binding (marked when its controller is the main window's), and what
/// the toolkit binds. Accelerators are matched onto items when the draft
/// is used (`crate::accels`), since the accelerator table is not part of
/// the harvest.
pub fn build_draft(identity: BinaryIdentity, result: scan::ScanResult) -> AppDraft {
    let mut draft = AppDraft {
        identity,
        dependencies: Vec::new(),
        menus: Vec::new(),
        shortcuts: Vec::new(),
        bindings: Vec::new(),
        toolkit: ToolkitDraft {
            libadwaita: links_libadwaita(&result.needed),
            gtk3: links(&result.needed, "libgtk-3.so"),
            gtk4: links(&result.needed, "libgtk-4.so"),
            shortcuts_dialogs: Vec::new(),
        },
        sources: Vec::new(),
        warnings: result.warnings,
    };
    let mut refs = Vec::new();
    let mut binds = Vec::new();
    for doc in &result.docs {
        match xml::parse(&doc.text) {
            Ok(root) => {
                draft.menus.extend(builder::menus_checked(&root, &doc.provenance, &mut draft.warnings));
                draft.shortcuts.extend(shortcuts::shortcuts(&root, &doc.provenance));
                refs.push((doc.provenance.clone(), attach::scan(&root)));
                binds.push(bindings::scan(&root, &doc.provenance));
                draft.toolkit.shortcuts_dialogs.extend(adw_shortcuts_dialog(&root, &doc.provenance));
            }
            Err(e) => draft.warnings.push(format!("{}: {e}", doc.provenance.describe())),
        }
        draft.sources.push(doc.provenance.clone());
    }
    attach::mark(&mut draft.menus, &refs);
    draft.bindings = bindings::resolve(binds);
    draft
}

/// Whether the binary links libadwaita itself.
fn links_libadwaita(needed: &[String]) -> bool {
    links(needed, "libadwaita-1.so")
}

/// Whether the binary itself links the library whose soname starts with
/// `soname` (`libgtk-4.so` for `libgtk-4.so.1`).
fn links(needed: &[String], soname: &str) -> bool {
    needed.iter().any(|n| n.starts_with(soname))
}

/// The resource directory of a `shortcuts-dialog.ui` whose first
/// top-level object or template is an `AdwShortcutsDialog`: the resource
/// AdwApplication loads as the app's shortcuts dialog.
pub(crate) fn adw_shortcuts_dialog(root: &xml::Element, provenance: &Provenance) -> Option<String> {
    let dir = provenance.resource()?.strip_suffix("/shortcuts-dialog.ui")?;
    let top = root.elements().find(|e| matches!(e.name.as_str(), "object" | "template"))?;
    let class = if top.name == "object" { top.attr("class") } else { top.attr("parent") };
    (class == Some("AdwShortcutsDialog") && !dir.is_empty()).then(|| dir.to_string())
}
