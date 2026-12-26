//! `snake dump --placements [--installed]`: an offline dry run of where
//! the frame puts each app's untitled sections (gtk4-inject-r2 F2, F4).
//!
//! For every app snake's harvest cache lists (and with `--installed`,
//! every other `.desktop` app in the top level of the XDG `applications`
//! directories), the frame resolution step 4 builds from the app's own
//! files (as `snake dump <app> --frame` builds it), and for each untitled
//! section: its items, the frame menu it went to, the rule that decided
//! and every item's vote (`frame::untitled`, `frame::votes`). An app with
//! none gets one line, as does one that cannot be harvested.
//!
//! Read-only: no bus, nothing written. The cache only names the apps
//! (each file's app id and binary); every app is harvested again in
//! memory, never through the cache, so the report shows what this build
//! of snake makes of the files on disk now. A curated menu, when the app
//! has one, wins on the bar (step 1): its line says so. Live inputs
//! (AT-SPI actions, an exported menu) are not read. Apps are listed by id.
//!
//! Rule 4 (stateful items vote View) sees only radio choices here: an
//! item's target is in the `.ui`, a boolean toggle's state is not, so a
//! toggle casts no vote (the header says so; RB2-2, `frame::votes`). A
//! live GMenu frame built on menu open can see those toggles and place a
//! mixed section differently.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::accels::{self as accel_tables, AccelDirs};
use crate::config::app_name::app_name;
use crate::config::curated::{find_curated, MenuDirs};
use crate::frame::untitled::Placement;
use crate::frame::{self, FrameInput};
use crate::harvest::{desktop, exec, harvest_fresh, HarvestEnv};

use crate::resolve::harvested::Harvested;
use crate::resolve::layout_menus;

mod render;
pub(crate) use render::render;
#[cfg(test)]
pub(crate) use render::render_app;

/// The option that selects this report.
pub(crate) const FLAG: &str = "--placements";
pub(crate) const USAGE: &str = "usage: snake dump --placements [--installed]";

/// Where the report found an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    Cache,
    Installed,
}

/// What resolving one app gave.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Outcome {
    /// Its untitled sections (none when it has no untitled menu), and
    /// whether a curated menu wins on the bar instead.
    Frame {
        placements: Vec<Placement>,
        curated: bool,
    },
    /// The harvest found none of the app's own menus: step 4 shows none,
    /// so no untitled section.
    NoMenus,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AppReport {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) binary: String,
    pub(crate) found: Found,
    pub(crate) outcome: Outcome,
}

/// Runs the report with `args` (after `dump`, without `--placements`).
pub(crate) fn run(
    args: &[String],
    env: HarvestEnv,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32 {
    let installed = match args {
        [] => false,
        [a] if a == "--installed" => true,
        _ => {
            let _ = writeln!(
                err,
                "snake dump: unexpected arguments with {FLAG}: {}\n{USAGE}",
                args.join(" ")
            );
            return 2;
        }
    };
    let dirs = MenuDirs::from_env();
    let mut apps: BTreeMap<String, (Option<PathBuf>, Found)> = BTreeMap::new();
    for (id, binary) in cached_apps(env.cache_dir.as_deref()) {
        apps.entry(id).or_insert((binary, Found::Cache));
    }
    if installed {
        for id in installed_ids(&env.data_dirs) {
            apps.entry(id).or_insert((None, Found::Installed));
        }
    }
    let reports: Vec<AppReport> = apps
        .into_iter()
        .map(|(id, (binary, found))| report(&id, binary, found, &env, &dirs))
        .collect();
    let _ = write!(out, "{}", render(&reports, installed));
    0
}

/// The (app id, binary) of every cache file, read as JSON only. A file
/// with no app id is named by its binary; an unreadable one by its name.
pub(crate) fn cached_apps(cache_dir: Option<&Path>) -> Vec<(String, Option<PathBuf>)> {
    let Some(dir) = cache_dir.map(|d| d.join("harvest")) else {
        return vec![];
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return vec![];
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|x| x == "json")
                && !p
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let v: Option<serde_json::Value> = std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
            let binary = v
                .as_ref()
                .and_then(|v| v["draft"]["identity"]["path"].as_str())
                .map(PathBuf::from);
            let id = v
                .as_ref()
                .and_then(|v| v["app_id"].as_str().map(str::to_string));
            let id = id.or_else(|| binary.as_ref().map(|b| b.display().to_string()));
            (id.unwrap_or_else(|| path.display().to_string()), binary)
        })
        .collect()
}

/// The ids of the `.desktop` files at the top of each `applications`
/// directory.
pub(crate) fn installed_ids(data_dirs: &[PathBuf]) -> Vec<String> {
    let mut ids = vec![];
    for dir in desktop::application_dirs(data_dirs) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(id) = name.strip_suffix(".desktop").filter(|_| e.path().is_file()) {
                ids.push(id.to_string());
            }
        }
    }
    ids.sort();
    ids.dedup();
    ids
}

/// One app: harvested in memory from `binary` (the cache's), or from the
/// binary its desktop file names.
fn report(
    id: &str,
    binary: Option<PathBuf>,
    found: Found,
    env: &HarvestEnv,
    dirs: &MenuDirs,
) -> AppReport {
    let name = app_name(id, dirs);
    let entry = desktop::find(id, &desktop::application_dirs(&env.data_dirs)).and_then(|p| {
        std::fs::read_to_string(&p)
            .ok()
            .map(|t| desktop::parse(&t, &p))
    });
    let binary = match (binary, &entry) {
        (Some(b), _) => Ok(b),
        (None, Some(e)) => exec::find_binary(e, &env.path_dirs).map_err(|e| e.to_string()),
        (None, None) => Err("no desktop file and no binary".to_string()),
    };
    let mut app = AppReport {
        id: id.into(),
        name,
        binary: String::new(),
        found,
        outcome: Outcome::NoMenus,
    };
    let binary = match binary {
        Ok(b) => b,
        Err(e) => {
            app.outcome = Outcome::Failed(e);
            return app;
        }
    };
    app.binary = binary.display().to_string();
    let no_cache = HarvestEnv {
        cache_dir: None,
        ..env.clone()
    };
    let draft = match harvest_fresh(&binary, Some(id), &no_cache) {
        Ok(d) => d,
        Err(e) => {
            app.outcome = Outcome::Failed(e.to_string());
            return app;
        }
    };
    let build_id = draft.identity.build_id.as_deref();
    let table = accel_tables::find(id, build_id, &AccelDirs::standard()).table;
    let harvested = Harvested::with_keys(&draft, Some(id), table.as_ref().map(|(_, b)| b));
    if harvested.menus.is_empty() {
        return app;
    }
    let curated = find_curated(id, Some(&app.name), dirs).curated.is_some();
    app.outcome = Outcome::Frame {
        placements: placements(&app.name, &harvested),
        curated,
    };
    app
}

/// The untitled sections of the frame step 4 builds from `harvested`.
pub(crate) fn placements(app_name: &str, harvested: &Harvested) -> Vec<Placement> {
    let input = FrameInput {
        app_name: app_name.into(),
        menus: harvested.menus.clone(),
        layout: layout_menus(Some(harvested), None),
        homepage: None,
        convention: frame::Convention::Gtk,
    };
    frame::build_traced(&input).1
}
