//! What the probe reads from files: the app's `.desktop` entry, the
//! binary it runs and that binary's build-id, how to launch it, and its
//! shortcuts dialog's `.ui`, the way the harvest finds them.

use std::path::PathBuf;

use crate::harvest::shortcuts::{dialog_sections, DialogSection};
use crate::harvest::{
    adw_shortcuts_dialog, desktop, exec, read_capped, scan, xml, HarvestEnv, MAX_BINARY,
};

#[derive(Clone, Debug)]
pub(crate) struct Source {
    pub(crate) desktop: PathBuf,
    pub(crate) binary: PathBuf,
    /// The binary, then `Exec`'s arguments without field codes.
    pub(crate) argv: Vec<String>,
    pub(crate) build_id: String,
    /// The dialog's resource path.
    pub(crate) dialog: String,
    pub(crate) sections: Vec<DialogSection>,
}

/// An application id as GApplication takes one (also a file name here):
/// two or more dot-separated elements of `[A-Za-z0-9_-]`, none starting
/// with a digit, at most 255 bytes.
pub(crate) fn app_id_is_valid(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    id.len() <= 255
        && parts.len() >= 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && !p.starts_with(|c: char| c.is_ascii_digit())
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}

/// The object path GApplication exports its actions at: the id with `.`
/// as `/` and `-` as `_`.
pub(crate) fn object_path(app_id: &str) -> String {
    format!("/{}", app_id.replace('.', "/").replace('-', "_"))
}

/// The command line the `.desktop` entry runs, with `binary` as the
/// program and its field codes (`%U`, `%f`, …) dropped (`%%` is `%`).
/// Only `binary` when `Exec` cannot be read.
pub(crate) fn launch_argv(exec_line: Option<&str>, binary: &str) -> Vec<String> {
    let mut argv = vec![binary.to_string()];
    let Some(args) = exec_line.and_then(|e| exec::tokenize(e).ok()) else {
        return argv;
    };
    let Ok(program) = exec::program(&args) else {
        return argv;
    };
    let Some(at) = args.iter().position(|a| *a == program) else {
        return argv;
    };
    for a in &args[at + 1..] {
        let code = a.len() == 2 && a.starts_with('%') && a != "%%";
        if !code {
            argv.push(a.replace("%%", "%"));
        }
    }
    argv
}

/// Everything the probe needs from the app's files.
pub(crate) fn locate(app_id: &str, env: &HarvestEnv) -> Result<Source, String> {
    let path = desktop::find(app_id, &desktop::application_dirs(&env.data_dirs))
        .ok_or_else(|| format!("no {app_id}.desktop in the applications directories"))?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let entry = desktop::parse(&text, &path);
    if entry.id != app_id {
        return Err(format!(
            "{} is the app {:?}, not {app_id:?}: give its id exactly",
            path.display(),
            entry.id
        ));
    }
    let binary = exec::find_binary(&entry, &env.path_dirs)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let io = |e: std::io::Error| format!("{}: {e}", binary.display());
    let data = read_capped(&binary, MAX_BINARY)
        .map_err(io)?
        .ok_or_else(|| format!("{}: larger than {} MiB", binary.display(), MAX_BINARY >> 20))?;
    let dirs = scan::ScanDirs {
        lib_dirs: env.lib_dirs.clone(),
        data_dirs: env.data_dirs.clone(),
    };
    let result = scan::scan(&binary, &data, Some(app_id), &dirs);
    let build_id = result.build_id.clone().ok_or_else(|| {
        format!(
            "{} has no build-id: a table entry is keyed by one",
            binary.display()
        )
    })?;
    let (dialog, sections) = dialog_of(app_id, &result.docs)?;
    Ok(Source {
        desktop: path,
        argv: launch_argv(entry.exec.as_deref(), &binary.display().to_string()),
        binary,
        build_id,
        dialog,
        sections,
    })
}

/// The dialog AdwApplication opens for `app.shortcuts`: a resource
/// `<base>/shortcuts-dialog.ui` whose root is an `AdwShortcutsDialog`.
/// With several, the one whose base is the app id's path (compared
/// case-insensitively: `org.example.Viewer` may use `/org/example/viewer`);
/// otherwise no choice is made.
pub(crate) fn dialog_of(
    app_id: &str,
    docs: &[scan::UiDoc],
) -> Result<(String, Vec<DialogSection>), String> {
    let mut found = Vec::new();
    for doc in docs {
        let Ok(root) = xml::parse(&doc.text) else {
            continue;
        };
        if let (Some(base), Some(sections)) = (
            adw_shortcuts_dialog(&root, &doc.provenance),
            dialog_sections(&root),
        ) {
            found.push((
                base,
                doc.provenance.resource().unwrap_or_default().to_string(),
                sections,
            ));
        }
    }
    let base = format!("/{}", app_id.replace('.', "/"));
    let total = found.len();
    if total > 1 {
        found.retain(|(b, _, _)| b.eq_ignore_ascii_case(&base));
    }
    match found.len() {
        1 => {
            let (_, resource, sections) = found.remove(0);
            Ok((resource, sections))
        }
        0 if total > 1 => Err(format!(
            "{total} shortcuts dialogs, none at {base}/shortcuts-dialog.ui"
        )),
        0 => Err(format!(
            "no AdwShortcutsDialog at <resource base>/shortcuts-dialog.ui{}",
            if docs.is_empty() {
                " (the binary carries no .ui documents)"
            } else {
                ""
            }
        )),
        n => Err(format!(
            "{n} shortcuts dialogs at {base}/shortcuts-dialog.ui"
        )),
    }
}
