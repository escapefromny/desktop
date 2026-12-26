//! `snake probe-accels <app-id> [--out <dir>]`: reads the keys a GTK 4 /
//! libadwaita app sets at runtime off its own shortcuts dialog, in the
//! headless harness, and writes them into the app's accelerator table
//! (B1-7, design R3-7). Generic: it takes any app id and names no app.
//! Run only on explicit command; the daemon never calls it.
//!
//! Steps: the app's `.desktop` entry, binary, build-id and
//! `shortcuts-dialog.ui` (`source`); the app headless, `app.shortcuts`
//! activated, the dialog read over AT-SPI (`live`, `read`); each shown
//! title paired with the `.ui` item in order (`pair`); the printed keys
//! read back as accelerators (`labels`); the table merged and checked
//! (`table`).

mod labels;
mod live;
mod pair;
mod read;
mod source;
mod table;

#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::PathBuf;

use crate::harvest::HarvestEnv;

/// What writes the entries, with its version (FORMAT.md's `tool`).
pub(crate) const TOOL: &str = concat!("snake probe-accels ", env!("CARGO_PKG_VERSION"));

pub(crate) const USAGE: &str = "usage: snake probe-accels <app-id> [--out <dir>]";

/// Exit statuses.
pub(crate) const EXIT_USAGE: i32 = 1;
pub(crate) const EXIT_APP: i32 = 2;
pub(crate) const EXIT_HARNESS: i32 = 3;
pub(crate) const EXIT_NO_SHORTCUTS: i32 = 4;
pub(crate) const EXIT_DIALOG: i32 = 5;
pub(crate) const EXIT_WRITE: i32 = 6;
pub(crate) const EXIT_TEARDOWN: i32 = 7;

pub(crate) const HELP: &str = "\
usage: snake probe-accels <app-id> [--out <dir>]

Reads the keyboard shortcuts a GTK 4 / libadwaita app sets while it runs
(gtk_application_set_accels_for_action), which none of its files state,
off its own shortcuts dialog, and writes them to <dir>/<app-id>.json, an
accelerator table (format 1, accels/FORMAT.md in the configs repo) keyed
by the build-id of the app's binary.

The app runs headless: a private session, system and accessibility bus
and a headless gnome-shell in a scratch directory (under
$SNAKE_HARNESS_TMP, else /tmp), started with a cleared environment, no
core dumps, in one process group that is torn down afterwards. Nothing
reaches the desktop's buses or display. /var/crash is compared before
and after; any new report is printed with its ProcCmdline.

The probe finds <app-id>.desktop, the binary it runs, the binary's
build-id and the AdwShortcutsDialog at <resource base>/shortcuts-dialog.ui;
starts the app (LANG=C.UTF-8, so titles are untranslated), activates its
`shortcuts` action over org.gtk.Actions, reads the dialog over AT-SPI,
pairs each shown title with the .ui's item in order within its section
(titles must match exactly), and keeps the items that name an action:
their first key, read back from its printed form (Ctrl+, -> <Primary>comma).
An existing entry for the same build-id is replaced; other builds stay.
An app whose dialog names no action gets an entry with no keys.

Options:
  --out <dir>   where the table is written (default: the current directory)
  -h, --help    this text

Exit status:
  0  the table was written
  1  usage error
  2  the app, its binary, its build-id or its shortcuts dialog .ui was not found
  3  the harness or the app did not start, or the app showed no window
  4  the app exports no `shortcuts` action (nothing else is tried)
  5  the dialog did not open, or does not pair with its .ui
  6  the table was not written: an existing file does not load, or the
     result would not load, or writing failed
  7  teardown was not clean (a process left, an isolation problem, a new
     /var/crash report); nothing is written
";

/// Runs `snake probe-accels` with `args` (after the subcommand).
pub(crate) fn run(
    args: &[String],
    env: HarvestEnv,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (app_id, dir) = match parse_args(args) {
        Ok(Some(a)) => a,
        Ok(None) => {
            let _ = write!(out, "{HELP}");
            return 0;
        }
        Err(e) => {
            let _ = writeln!(err, "snake probe-accels: {e}\n{USAGE}");
            return EXIT_USAGE;
        }
    };
    let fail = |err: &mut dyn Write, code: i32, msg: &str| {
        let _ = writeln!(err, "snake probe-accels: {msg}");
        code
    };
    if !dir.is_dir() {
        return fail(
            err,
            EXIT_WRITE,
            &format!("{}: not a directory", dir.display()),
        );
    }
    let src = match source::locate(&app_id, &env) {
        Ok(s) => s,
        Err(e) => return fail(err, EXIT_APP, &e),
    };
    let _ = writeln!(out, "{TOOL}: {app_id}");
    let _ = writeln!(out, "  desktop  {}", src.desktop.display());
    let _ = writeln!(
        out,
        "  binary   {} (build-id {})",
        src.binary.display(),
        src.build_id
    );
    let _ = writeln!(out, "  runs     {}", src.argv.join(" "));
    let items: usize = src.sections.iter().map(|s| s.items.len()).sum();
    let named = src
        .sections
        .iter()
        .flat_map(|s| &s.items)
        .filter(|i| i.action_name.is_some())
        .count();
    let _ = writeln!(
        out,
        "  dialog   {} ({} sections, {items} items, {named} naming an action)",
        src.dialog,
        src.sections.len()
    );
    let read = {
        let mut said = |line: &str| {
            let _ = writeln!(out, "  {line}");
        };
        live::read(&app_id, &src.argv, &mut said)
    };
    let shown = match read {
        Ok(s) => s,
        Err(f) => {
            let (code, msg) = match f {
                live::Failure::Harness(m) => (EXIT_HARNESS, m),
                live::Failure::NoShortcuts(m) => (EXIT_NO_SHORTCUTS, m),
                live::Failure::Dialog(m) => (EXIT_DIALOG, m),
                live::Failure::Teardown(m) => (
                    EXIT_TEARDOWN,
                    format!("teardown was not clean; nothing written:\n{m}"),
                ),
            };
            return fail(err, code, &msg);
        }
    };
    let paired = match pair::pair(&src.sections, &shown) {
        Ok(p) => p,
        Err(e) => {
            return fail(
                err,
                EXIT_DIALOG,
                &format!("the dialog does not pair with {}: {e}", src.dialog),
            )
        }
    };
    for line in &paired.lines {
        let _ = writeln!(out, "  {line}");
    }
    let build = table::NewBuild {
        build_id: src.build_id.clone(),
        tool: TOOL.into(),
        date: table::today(),
        keys: paired.keys,
    };
    match table::write(&dir, &app_id, &build) {
        Ok(path) => {
            let _ = writeln!(
                out,
                "wrote {} ({} keys for build-id {})",
                path.display(),
                build.keys.len(),
                build.build_id
            );
            0
        }
        Err(e) => fail(err, EXIT_WRITE, &e),
    }
}

/// (app id, output dir), or None for `--help`.
fn parse_args(args: &[String]) -> Result<Option<(String, PathBuf)>, String> {
    let mut app = None;
    let mut dir = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => return Ok(None),
            "--out" => match it.next() {
                Some(d) if dir.is_none() => dir = Some(PathBuf::from(d)),
                Some(_) => return Err("--out given twice".into()),
                None => return Err("--out needs a directory".into()),
            },
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            s if app.is_none() => app = Some(s.to_string()),
            s => return Err(format!("one app id only (also got {s:?})")),
        }
    }
    let app = app.ok_or("no app id")?;
    if !source::app_id_is_valid(&app) {
        return Err(format!("{app:?} is not an app id like org.example.App"));
    }
    Ok(Some((app, dir.unwrap_or_else(|| PathBuf::from(".")))))
}
