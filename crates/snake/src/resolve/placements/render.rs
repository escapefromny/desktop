//! The `--placements` report as text (`super`): a header, then one block
//! per app, in the order given.

use std::fmt::Write as _;

use super::{AppReport, Found, Outcome};
use crate::frame::untitled::Target;
use crate::resolve::dump::escape;

/// The report as text.
pub(crate) fn render(reports: &[AppReport], installed: bool) -> String {
    let mut s = String::from(
        "# snake dump --placements: where the frame puts each app's untitled sections\n",
    );
    s.push_str(
        "# step 4 from each app's own files, harvested again in memory; no bus, nothing written\n",
    );
    s.push_str(
        "# rule 4 (state) sees radio choices only: a boolean toggle's state is not in the files, so it casts no vote here\n",
    );
    let cached = reports.iter().filter(|r| r.found == Found::Cache).count();
    let _ = write!(
        s,
        "# apps: {} ({cached} from the harvest cache",
        reports.len()
    );
    if installed {
        let _ = write!(s, ", {} more installed", reports.len() - cached);
    }
    s.push_str(")\n");
    for r in reports {
        s.push('\n');
        s.push_str(&render_app(r));
    }
    s
}

/// One app: a line, then each untitled menu and its sections.
pub(crate) fn render_app(r: &AppReport) -> String {
    let found = match r.found {
        Found::Cache => "cache",
        Found::Installed => "installed",
    };
    let mut s = format!("{} {:?} [{found}]", escape(&r.id), r.name);
    if !r.binary.is_empty() {
        let _ = write!(s, " {}", escape(&r.binary));
    }
    let (placements, curated) = match &r.outcome {
        Outcome::Failed(e) => return format!("{s}: not harvested: {}\n", escape(e)),
        Outcome::NoMenus => return format!("{s}: no harvested menus\n"),
        Outcome::Frame {
            placements,
            curated,
        } => (placements, *curated),
    };
    if curated {
        s.push_str(" (a curated menu wins on the bar)");
    }
    if placements.is_empty() {
        return format!("{s}: no untitled sections\n");
    }
    s.push('\n');
    let mut menu = None;
    for p in placements {
        if menu != Some(p.menu) {
            menu = Some(p.menu);
            let from = p.provenance.split(" (app ").next().unwrap_or_default();
            let primary = if p.primary {
                " (the app's primary menu)"
            } else {
                ""
            };
            let _ = writeln!(s, "  untitled menu {}{primary}: {}", p.menu, escape(from));
        }
        let items: Vec<String> = p.items.iter().map(|i| escape(i)).collect();
        let target = match p.target {
            Target::App => "AppName",
            Target::Menu(role) => role.english(),
        };
        // One item dedupe or rule 1 took out of the menu.
        if !p.reason.is_vote() {
            let _ = writeln!(
                s,
                "    {} -> {target} ({})",
                items.join(", "),
                p.reason.describe()
            );
            continue;
        }
        let votes: Vec<String> = p
            .votes
            .iter()
            .map(|v| format!("{}={}/{}", escape(&v.item), v.role.english(), v.rule.name()))
            .collect();
        let votes = if votes.is_empty() {
            "none".to_string()
        } else {
            votes.join(", ")
        };
        let _ = writeln!(
            s,
            "    [{}] -> {target} ({}); votes: {votes}",
            items.join(", "),
            p.reason.describe()
        );
    }
    s
}
