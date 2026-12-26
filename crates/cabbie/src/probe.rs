//! `cabbie test`: what combos would do in a given context, and why
//! (`docs/cabbie-test.md`). The engine work is [`cabbie_core::probe`];
//! this module turns the command line into a scenario and prints the
//! report.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use cabbie_core::env::{normalize_desktop, normalize_distro};
use cabbie_core::probe::{self, Scenario};

use crate::cli::TestArgs;

/// The most taps `--taps` accepts.
pub const MAX_TAPS: usize = 100;

/// Loads `roots`, plays `args`, and prints the report to `out`. A bad flag
/// value or a state entry the config refuses is a usage error (2); a
/// config that fails to load prints its errors and returns 1.
pub fn run(args: &TestArgs, roots: &[PathBuf], out: &mut impl Write, err: &mut impl Write) -> u8 {
    let scenario = match scenario(args) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(err, "cabbie test: {e}");
            return crate::EXIT_USAGE;
        }
    };
    let config = match cabbie_config::load(roots) {
        Ok(c) => Arc::new(c),
        Err(errors) => {
            for e in errors.iter() {
                let _ = writeln!(err, "{e}");
            }
            return crate::EXIT_FAILURE;
        }
    };
    match probe::run(&config, &scenario) {
        Ok(report) => {
            let _ = write!(out, "{report}");
            0
        }
        Err(e) => {
            let _ = writeln!(err, "cabbie test: {e}");
            crate::EXIT_USAGE
        }
    }
}

/// The scenario `args` describe. Desktop and distro names are normalized
/// as the daemon normalizes the environment (`GNOME` → `gnome`).
pub fn scenario(args: &TestArgs) -> Result<Scenario, String> {
    let mut s = Scenario::new(&args.app);
    if let Some(id) = &args.app_id {
        s.focus.app_id = id.clone();
    }
    if let Some(title) = &args.title {
        s.focus.title = title.clone();
    }
    if let Some(k) = &args.kbtype {
        s.keyboard = Scenario::keyboard(k)?;
    }
    if let Some(d) = &args.device {
        s.device = d.clone();
    }
    if let Some(d) = &args.desktop {
        s.env.desktop = normalize_desktop(d);
    }
    if let Some(d) = &args.distro {
        s.env.distro = normalize_distro(d);
    }
    if let Some(v) = &args.desktop_version {
        let major = v
            .parse()
            .map_err(|_| format!("`--desktop-version {v}`: expected a major version number"))?;
        s.env.desktop_version = Some(major);
    }
    if let Some(v) = &args.numlock {
        s.numlock = Scenario::switch("--numlock", v)?;
    }
    if let Some(v) = &args.capslock {
        s.capslock = Scenario::switch("--capslock", v)?;
    }
    if let Some(v) = &args.taps {
        s.taps = v
            .parse()
            .ok()
            .filter(|n| (1..=MAX_TAPS).contains(n))
            .ok_or_else(|| format!("`--taps {v}`: expected a number from 1 to {MAX_TAPS}"))?;
    }
    for text in &args.settings {
        s.settings.push(Scenario::setting(text)?);
    }
    for text in &args.features {
        s.features.push(Scenario::feature(text)?);
    }
    for text in &args.states {
        s.state.push(Scenario::state_entry(text)?);
    }
    for text in &args.steps {
        s.steps.push(Scenario::step(text)?);
    }
    Ok(s)
}

#[cfg(test)]
mod tests;
