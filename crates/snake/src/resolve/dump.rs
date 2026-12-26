//! `snake dump <app> --frame`: the bar resolution step 4 builds for an app
//! from its files alone (its harvested main menu, placed with the layout
//! table using the actions its own `.ui` files know), each item with its
//! sources in order. The live parts (AT-SPI presence, exported actions)
//! are left out: the dump reads files only and never connects to a bus.
//! `--atspi <file>` stands in for the window's AT-SPI action list (names
//! separated by whitespace, as a headless run reads them): the layout
//! table places from it as on focus, and each AT-SPI source the list
//! lacks is marked absent (the item shows disabled, design.md L1-4).
//! A starting point for a curated menu. A summary of where the keys came
//! from ends it (`crate::accels::annotate::summary`). With `--json`, the
//! frame as snake sends it instead: each menu's items in wire form.

use std::collections::BTreeSet;

use std::fmt::Write as _;

use crate::accels::annotate::summary;
use crate::config::accels::{self, AccelDirs};
use crate::frame::{self, FrameInput};
use crate::harvest::dump::{parse_args, USAGE};
use crate::harvest::{harvest_app, HarvestEnv};
use crate::menu::{Item, Kind, Source};
use crate::config::app_name::{app_name_of_file, NameEnv};
use crate::config::curated::MenuDirs;

use super::avail::Sources;
use super::harvested::Harvested;
use super::layout_menus;

/// The option that selects this view.
pub(crate) const FLAG: &str = "--frame";

/// Runs the dump with `args` (after `dump`, without `--frame`); returns
/// the exit code.
pub(crate) fn run(args: &[String], env: HarvestEnv, out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> i32 {
    let args = match parse_args(args) {
        Ok(a) => a,
        Err(e) => {
            let _ = writeln!(err, "snake dump: {e}\n{USAGE}");
            return 2;
        }
    };
    let live = match args.atspi.as_deref().map(std::fs::read_to_string) {
        None => None,
        Some(Ok(text)) => Some(text.split_whitespace().map(str::to_string).collect::<BTreeSet<String>>()),
        Some(Err(e)) => {
            let _ = writeln!(err, "snake dump: --atspi: {e}");
            return 1;
        }
    };
    let env = if args.no_cache { HarvestEnv { cache_dir: None, ..env } } else { env };
    match harvest_app(&args.query, &env) {
        Ok(h) => {
            let dirs = MenuDirs::from_env();
            let name = app_name_of_file(&h.desktop.id, &h.desktop.path, &dirs, NameEnv::process());
            let build_id = h.draft.identity.build_id.as_deref();
            let found = accels::find(&h.desktop.id, build_id, &AccelDirs::standard());
            for e in &found.errors {
                let _ = writeln!(err, "snake dump: accelerator table skipped: {e}");
            }
            let build = found.table.as_ref().map(|(_, b)| b);
            let harvested = Harvested::with_keys(&h.draft, Some(&h.desktop.id), build);
            if args.json {
                let mut v = to_json(&name, &harvested, live.as_ref());
                v["accelerator_table"] = found.describe(build_id).into();
                let _ = writeln!(out, "{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                return 0;
            }
            let _ = write!(out, "{}", render(&name, &harvested, live.as_ref()));
            let _ = write!(out, "\n{}", summary(&harvested.keys, &found.describe(build_id), &harvested.key_notes));
            0
        }
        Err(e) => {
            let _ = writeln!(err, "snake dump: {e}");
            1
        }
    }
}

fn input(app_name: &str, harvested: &Harvested, live: Option<&BTreeSet<String>>) -> FrameInput {
    FrameInput {
        app_name: app_name.into(),
        menus: harvested.menus.clone(),
        layout: layout_menus(Some(harvested), live),
        homepage: None,
        // Step 4: a GTK4 app, by its own files.
        convention: frame::Convention::Gtk,
    }
}

/// The frame as snake sends it (`--json`): each menu's label and key, and
/// its items in the wire form the extension renders. With `live`, an
/// AT-SPI source the list lacks shows disabled; the app's exported
/// actions are not read, so items run only by them show as without.
pub(crate) fn to_json(app_name: &str, harvested: &Harvested, live: Option<&BTreeSet<String>>) -> serde_json::Value {
    let frame = frame::build(&input(app_name, harvested, live));
    let avail = Sources {
        atspi: live.cloned(),
        ..Default::default()
    };
    let menus: Vec<serde_json::Value> = frame
        .menus
        .iter()
        .map(|m| {
            let items = frame.render(&format!("k:{}", m.key), &avail).unwrap_or_default();
            serde_json::json!({ "label": m.label, "key": m.key, "items": items })
        })
        .collect();
    serde_json::json!({ "app": app_name, "menus": menus })
}

/// The frame as text: each menu, then its items indented, with sources;
/// `live` stands in for the window's AT-SPI actions when given.
pub(crate) fn render(app_name: &str, harvested: &Harvested, live: Option<&BTreeSet<String>>) -> String {
    let input = input(app_name, harvested, live);
    let mut s = match live {
        None => format!("Frame for {app_name:?} (step 4, from the app's files; live state not read)\n"),
        Some(l) => format!("Frame for {app_name:?} (step 4, from the app's files and {} AT-SPI actions given)\n", l.len()),
    };
    for menu in frame::build(&input).menus {
        let _ = writeln!(s, "{} [k:{}]", escape(&menu.label), menu.key);
        lines(&menu.items, 1, live, &mut s);
    }
    s
}

fn lines(items: &[Item], depth: usize, live: Option<&BTreeSet<String>>, s: &mut String) {
    let pad = "  ".repeat(depth);
    for item in items {
        match &item.kind {
            Kind::Separator => {
                let _ = writeln!(s, "{pad}---");
            }
            Kind::Builtin(name) => {
                let _ = writeln!(s, "{pad}({name})");
            }
            Kind::Submenu => {
                let _ = writeln!(s, "{pad}{} >", escape(&item.label));
                lines(&item.children, depth + 1, live, s);
            }
            Kind::Item => {
                let accel = if item.accel.is_empty() { String::new() } else { format!("  [{}]", escape(&item.accel)) };
                let sources: Vec<String> = item.sources.iter().map(|x| source(x, live)).collect();
                let _ = writeln!(s, "{pad}{}{accel}  <- {}  ({})", escape(&item.label), sources.join(", "), escape(&item.provenance));
            }
        }
    }
}

fn source(s: &Source, live: Option<&BTreeSet<String>>) -> String {
    match s {
        Source::AtspiAction { name } if live.is_some_and(|l| !l.contains(name)) => format!("atspi {} (absent)", escape(name)),
        Source::GtkAction { name, target: None } => format!("exported {}", escape(name)),
        Source::GtkAction { name, target: Some(t) } => format!("exported {}({})", escape(name), escape(t)),
        Source::AtspiAction { name } => format!("atspi {}", escape(name)),
        Source::Gtk3Node { path } => format!("gtk3 {}", escape(path)),
        Source::Keys { accel } => format!("keys {}", escape(accel)),
        Source::Url(u) => format!("url {}", escape(u)),
        Source::Exec(e) => format!("exec {}", escape(e)),
        Source::GMenu { action, target: None } => format!("gmenu {}", escape(action)),
        Source::GMenu { action, target: Some(t) } => format!("gmenu {}({})", escape(action), escape(&t.text)),
        Source::Dbusmenu { id } => format!("dbusmenu {id}"),
    }
}

/// Text from the app's files with control characters escaped.
pub(crate) fn escape(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { c.escape_debug().to_string() } else { c.to_string() }).collect()
}

#[cfg(test)]
mod tests {
    use super::source;
    use crate::gmenu::Target;
    use crate::menu::Source;

    #[test]
    fn a_gmenu_source_shows_its_target_as_exported_ones_do() {
        let gmenu = |target: Option<&str>| Source::GMenu { action: "win.mode".into(), target: target.map(Target::string) };
        assert_eq!(source(&gmenu(None), None), "gmenu win.mode");
        assert_eq!(source(&gmenu(Some("basic")), None), "gmenu win.mode(basic)");
        assert_eq!(source(&gmenu(Some("a\nb")), None), "gmenu win.mode(a\\nb)");
    }
}
