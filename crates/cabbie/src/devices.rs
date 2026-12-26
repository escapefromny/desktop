//! `cabbie devices`: lists every input device with its classification,
//! keyboard type, synthetic ID and the reason, as `serve` would classify it
//! under the current config, with the runtime settings in `runtime.toml`
//! layered over it as `serve` layers them. Reads sysfs only and never
//! opens a device; reads `runtime.toml` and never writes it.

use std::io::Write;
use std::path::{Path, PathBuf};

use cabbie_dbus::runtime::{RuntimeStore, runtime_path};
use cabbie_devices::Mode;
use cabbie_devices::linux::sysfs::Roots;
use cabbie_devices::listing::list;

/// Lists the devices under `sys` (the real `/sys` and `/dev` in `main`),
/// with the config from `roots` and this user's `runtime.toml`.
pub fn run(roots: &[PathBuf], sys: &Roots, out: &mut impl Write, err: &mut impl Write) -> u8 {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let state = std::env::var_os("XDG_STATE_HOME");
    let runtime = runtime_path(state.as_deref(), home.as_deref());
    run_with(roots, sys, runtime.as_deref(), out, err)
}

/// [`run`] with the runtime settings from `runtime` (none without one).
pub fn run_with(
    roots: &[PathBuf],
    sys: &Roots,
    runtime: Option<&Path>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    let config = match cabbie_config::load(roots) {
        Ok(c) => c,
        Err(errors) => {
            for e in errors.iter() {
                let _ = writeln!(err, "{e}");
            }
            return crate::EXIT_FAILURE;
        }
    };
    let mut settings = *config.settings();
    if let Some(path) = runtime {
        // Loading never writes the file, nor creates it.
        let (store, problem) = RuntimeStore::load(path);
        if let Some(problem) = problem {
            let _ = writeln!(err, "cabbie devices: {problem}");
        }
        settings = store.state().apply(config.features(), &settings).1;
    }
    let (listed, unreadable) = match list(sys, &config, &settings, &Mode::Normal) {
        Ok(found) => found,
        Err(e) => {
            let _ = writeln!(
                err,
                "cabbie devices: cannot list {}: {e}",
                sys.input_dir().display()
            );
            return crate::EXIT_FAILURE;
        }
    };
    if listed.is_empty() && unreadable.is_empty() {
        let _ = writeln!(out, "no input devices");
    }
    for (i, device) in listed.iter().enumerate() {
        if i > 0 {
            let _ = writeln!(out);
        }
        let _ = write!(out, "{device}");
    }
    for u in &unreadable {
        let _ = writeln!(
            err,
            "{}: cannot read its sysfs attributes: {}",
            u.event, u.error
        );
    }
    0
}

#[cfg(test)]
mod tests;
