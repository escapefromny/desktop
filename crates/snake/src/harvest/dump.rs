//! `snake dump <app-id | file.desktop> [--json] [--no-cache]`: print what
//! the harvester builds for an app (`--frame`: the bar step 4 builds from
//! it, `crate::resolve::dump`), as a starting point for a curated menu.
//! (`snake dump --placements [--installed]`, with no app: where the frame
//! puts every app's untitled sections, `crate::resolve::placements`.)
//! It reads files only and never connects to a bus. Each item shows the
//! key `crate::accels` gives it and where that came from; a summary ends
//! the text: the accelerator table used, the actions whose key exists only
//! at runtime, and the conflicts given up.

use super::model::{AccelFrom, AppDraft, Label, MenuEntry, MenuGroup, MenuItemDraft};
use crate::accels::annotate::{annotate, summary};
use crate::accels::{AppKeys, Inputs};
use crate::config::accels::{self, AccelDirs};
use super::{harvest_app, AppHarvest, HarvestEnv};
use serde::Serialize;
use std::fmt::Write as _;

pub const USAGE: &str = "usage: snake dump <app-id | path/to/app.desktop> [--frame [--atspi <file>]] [--json] [--no-cache]\n       snake dump --placements [--installed]";

#[derive(Debug, PartialEq, Eq)]
pub struct DumpArgs {
    pub query: String,
    pub json: bool,
    pub no_cache: bool,
    /// `--atspi <file>` (with `--frame`): the window's AT-SPI action names,
    /// separated by whitespace, as if read live.
    pub atspi: Option<String>,
}

/// Parse the arguments after `dump`.
pub fn parse_args(args: &[String]) -> Result<DumpArgs, String> {
    let (mut query, mut json, mut no_cache, mut atspi) = (None, false, false, None);
    let mut args = args.iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--json" => json = true,
            "--no-cache" => no_cache = true,
            "--atspi" => atspi = Some(args.next().ok_or("--atspi needs a file")?.clone()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s if query.is_none() => query = Some(s.to_string()),
            s => return Err(format!("unexpected argument {s}")),
        }
    }
    let query = query.ok_or("missing app id or desktop file")?;
    Ok(DumpArgs { query, json, no_cache, atspi })
}

/// Run `snake dump`; returns the process exit code.
pub fn run(args: &[String], env: HarvestEnv, out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> i32 {
    let args = match parse_args(args) {
        Ok(a) if a.atspi.is_some() => {
            let _ = writeln!(err, "snake dump: --atspi needs --frame\n{USAGE}");
            return 2;
        }
        Ok(a) => a,
        Err(e) => {
            let _ = writeln!(err, "snake dump: {e}\n{USAGE}");
            return 2;
        }
    };
    let env = if args.no_cache { HarvestEnv { cache_dir: None, ..env } } else { env };
    match harvest_app(&args.query, &env) {
        Ok(mut h) => {
            // Each item's key, from the static sources and the table.
            let found = accels::find(&h.desktop.id, h.draft.identity.build_id.as_deref(), &AccelDirs::standard());
            for e in &found.errors {
                let _ = writeln!(err, "snake dump: accelerator table skipped: {e}");
            }
            let build = found.table.as_ref().map(|(_, b)| b);
            let keys = AppKeys::new(Inputs::from_draft(&h.draft, Some(&h.desktop.id), build));
            let mut notes = vec![];
            for menu in &mut h.draft.menus {
                notes.extend(annotate(&mut menu.entries, &keys).into_iter().filter(|n| !notes.contains(n)).collect::<Vec<_>>());
            }
            let text = match args.json {
                true => to_json(&h),
                false => {
                    let table = found.describe(h.draft.identity.build_id.as_deref());
                    format!("{}

{}", render(&h), summary(&keys, &table, &notes).trim_end())
                }
            };
            let _ = writeln!(out, "{text}");
            0
        }
        Err(e) => {
            let _ = writeln!(err, "snake dump: {e}");
            1
        }
    }
}

#[derive(Serialize)]
struct JsonDump<'a> {
    app_id: &'a str,
    name: Option<&'a str>,
    desktop_file: &'a std::path::Path,
    cached: bool,
    #[serde(flatten)]
    draft: &'a AppDraft,
}

pub fn to_json(h: &AppHarvest) -> String {
    let dump = JsonDump {
        app_id: &h.desktop.id,
        name: h.desktop.name.as_deref(),
        desktop_file: &h.desktop.path,
        cached: h.cached,
        draft: &h.draft,
    };
    serde_json::to_string_pretty(&dump).unwrap_or_default()
}

/// Text from an app's files with control characters (and bidi controls)
/// escaped as labels escape them (`\n`, `\u{1b}`), without the quotes.
pub(crate) fn esc(s: &str) -> String {
    let bidi = |c: char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    s.chars()
        .map(|c| if c.is_control() || bidi(c) { c.escape_debug().to_string() } else { c.to_string() })
        .collect()
}

fn label(l: &Option<Label>) -> String {
    l.as_ref().map(|l| format!("{:?}", l.text)).unwrap_or_default()
}

fn item_line(it: &MenuItemDraft) -> String {
    let mut s = match &it.custom {
        Some(c) => format!("custom {c:?}"),
        None => format!("item {}", label(&it.label)),
    };
    if let Some(a) = &it.action {
        let _ = write!(s, " -> {}", esc(a));
    }
    if let Some(t) = &it.target {
        let _ = write!(s, "({}{})", esc(&t.value), t.variant_type.as_ref().map(|v| format!(" as {}", esc(v))).unwrap_or_default());
    }
    if let Some(acc) = &it.accel {
        let from = match it.accel_from {
            Some(AccelFrom::MenuAttribute) | None => "",
            Some(AccelFrom::ShortcutAction) => " by action",
            Some(AccelFrom::ShortcutTitle) => " by title",
            Some(AccelFrom::Table) => " from the table",
            Some(AccelFrom::GtkShortcut) => " from a GtkShortcut",
            Some(AccelFrom::Toolkit) => " from the toolkit",
        };
        let _ = write!(s, "  [{}{from}]", esc(acc));
    } else if it.shortcut_title.is_some() {
        s.push_str("  [in shortcuts, accel at runtime]");
    }
    if let Some(h) = &it.hidden_when {
        let _ = write!(s, "  hidden-when={}", esc(h));
    }
    s
}

fn group_line(kind: &str, g: &MenuGroup) -> String {
    let mut s = kind.to_string();
    if g.label.is_some() {
        let _ = write!(s, " {}", label(&g.label));
    }
    if let Some(h) = &g.display_hint {
        let _ = write!(s, "  display-hint={}", esc(h));
    }
    s
}

fn entries(out: &mut String, es: &[MenuEntry], depth: usize) {
    for e in es {
        let pad = "  ".repeat(depth);
        match e {
            MenuEntry::Item(it) => {
                let _ = writeln!(out, "{pad}{}", item_line(it));
            }
            MenuEntry::Section(g) | MenuEntry::Submenu(g) => {
                let kind = if matches!(e, MenuEntry::Section(_)) { "section" } else { "submenu" };
                let _ = writeln!(out, "{pad}{}", group_line(kind, g));
                entries(out, &g.entries, depth + 1);
            }
        }
    }
}

/// The readable tree.
pub fn render(h: &AppHarvest) -> String {
    let d = &h.draft;
    let mut out = String::new();
    let _ = writeln!(out, "App: {} ({})", esc(&h.desktop.id), esc(h.desktop.name.as_deref().unwrap_or("?")));
    let _ = writeln!(out, "Desktop file: {}", esc(&h.desktop.path.display().to_string()));
    let build = d.identity.build_id.as_deref().map(|b| format!(", build-id {b}")).unwrap_or_default();
    let cached = if h.cached { " [from cache]" } else { "" };
    let binary = esc(&d.identity.path.display().to_string());
    let _ = writeln!(out, "Binary: {binary} ({} bytes{build}){cached}", d.identity.size);
    for dep in &d.dependencies {
        let _ = writeln!(out, "  also read: {}", esc(&dep.path.display().to_string()));
    }
    let _ = writeln!(out, "UI documents: {}", d.sources.len());
    let _ = writeln!(out, "\nMenus: {}", d.menus.len());
    for m in &d.menus {
        let bar = if m.shown_in_bar { "  [shown in a bar]" } else { "" };
        let _ = writeln!(out, "\nmenu {:?}  ({}){bar}", m.id, esc(&m.provenance.describe()));
        entries(&mut out, &m.entries, 1);
    }
    let with_accel = d.shortcuts.iter().filter(|s| s.accelerator.is_some()).count();
    let with_action = d.shortcuts.iter().filter(|s| s.action_name.is_some()).count();
    let _ = writeln!(out, "\nShortcuts: {} ({with_accel} with accelerator, {with_action} with action name)", d.shortcuts.len());
    for s in &d.shortcuts {
        let group = s.group.as_deref().map(|g| format!("{} / ", esc(g))).unwrap_or_default();
        let key = s.accelerator.as_deref().or(s.action_name.as_deref()).unwrap_or("");
        let _ = writeln!(out, "  {group}{}  {}", esc(&s.title.text), esc(key));
    }
    if !d.warnings.is_empty() {
        let _ = writeln!(out, "\nWarnings: {}", d.warnings.len());
        for w in &d.warnings {
            let _ = writeln!(out, "  {}", esc(w));
        }
    }
    out.trim_end().to_string()
}
