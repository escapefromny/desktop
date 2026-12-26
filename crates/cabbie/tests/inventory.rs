//! The inventory tests (keys-defaults.md, Test plan): every row of the
//! behavior inventory, generated into `tests/inventory/*.cases` by
//! `tools/inventory-tests/generate.py`, played against the shipped tree.
//!
//! `tests/inventory/expected-failures.txt` lists cases that cannot pass yet,
//! each with its reason. Those must still fail: one that starts passing
//! fails this test until it is taken off the list, so the list cannot hide
//! a fixed case or keep a stale one.

#[path = "inventory/cases.rs"]
mod cases;
mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use cabbie_core::env::Environment;
use cabbie_core::probe::{self, Scenario};
use cases::Case;
use support::{Driver, config};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/inventory")
}

/// `file -> case count` from the MANIFEST, checked against the directory.
fn manifest() -> BTreeMap<String, usize> {
    let text = fs::read_to_string(dir().join("MANIFEST")).expect("MANIFEST");
    let mut files = BTreeMap::new();
    let mut total = None;
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let (name, n) = line.split_once(' ').expect("`name count`");
        let n: usize = n.parse().expect("a count");
        if name == "total" {
            total = Some(n);
        } else {
            files.insert(name.to_owned(), n);
        }
    }
    assert_eq!(total, Some(files.values().sum()), "MANIFEST total");
    let on_disk: Vec<String> = fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".cases"))
        .collect();
    let mut on_disk = on_disk;
    on_disk.sort();
    assert_eq!(on_disk, files.keys().cloned().collect::<Vec<_>>());
    files
}

/// `id -> reason` for the cases that must fail for now.
fn expected_failures() -> BTreeMap<String, String> {
    let text = fs::read_to_string(dir().join("expected-failures.txt")).expect("list");
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (id, why) = l.split_once(' ').expect("`<case id> <reason>`");
            (id.to_owned(), why.trim().to_owned())
        })
        .collect()
}

fn scenario(c: &Case) -> Scenario {
    let mut s = Scenario::new(&c.app);
    s.focus.title = c.title.clone();
    s.keyboard = Scenario::keyboard(&c.kbtype).unwrap();
    s.env = Environment {
        desktop: c.desktop.clone(),
        distro: c.distro.clone(),
        desktop_version: c.desktop_version,
    };
    for text in &c.settings {
        s.settings.push(Scenario::setting(text).unwrap());
    }
    for text in &c.features {
        s.features.push(Scenario::feature(text).unwrap());
    }
    s.state = c.state.clone();
    s.taps = c.taps;
    s
}

/// `hold:A+B`: A pressed and held past the multipurpose timeout, then B
/// tapped, then A released.
fn hold(s: &Scenario, step: &str) -> String {
    let (a, b) = step.split_once('+').expect("hold:A+B");
    let mut d = Driver::new(s);
    let timeout = config().timeouts().global().multipurpose;
    d.press(a);
    d.wait(timeout + Duration::from_millis(1));
    d.tap(b);
    d.release(a);
    d.flush();
    d.take()
}

/// Plays `c`; `Err` describes how it differs from its expectation.
fn play(c: &Case) -> Result<(), String> {
    let mut s = scenario(c);
    let mut got = Vec::new();
    let probed = c.steps[0].0 != "groups:" && !c.steps[0].0.starts_with("hold:");
    if !probed && (!c.state_after.is_empty() || c.action.is_some()) {
        return Err("only a probed case can check state_after or action".into());
    }
    if c.steps[0].0 == "groups:" {
        let mut groups = cabbie_core::context::matched_groups(&config(), &s.focus);
        groups.sort();
        got.push(groups.join(", "));
    } else if let Some(step) = c.steps[0].0.strip_prefix("hold:") {
        assert_eq!(c.steps.len(), 1, "{}: a hold case has one step", c.at);
        got.push(hold(&s, step));
    } else {
        for (step, _) in &c.steps {
            s.steps
                .push(Scenario::step(step).map_err(|e| format!("step: {e}"))?);
        }
        let report = probe::run(&config(), &s).map_err(|e| format!("scenario: {e}"))?;
        got = support::outputs(&report);
        if let Some(want) = &c.action {
            if c.steps.len() != 1 {
                return Err("a case with an action has one step".into());
            }
            let have = deciding_action(&report.steps[0]);
            if have != Some(want.as_str()) {
                return Err(format!(
                    "action: expected `{want}`, got {have:?}\n{}",
                    report.steps[0]
                ));
            }
        }
        for (name, want) in &c.state_after {
            let have = support::state(&report, name);
            if &have != want {
                return Err(format!(
                    "state {name}: expected {want:?}, got {have:?}\n{report}"
                ));
            }
        }
        for (i, ((step, want), have)) in c.steps.iter().zip(&got).enumerate() {
            if want != have {
                let r = &report.steps[i];
                return Err(format!("step {step}: expected `{want}`, got `{have}`\n{r}"));
            }
        }
        return Ok(());
    }
    let (step, want) = &c.steps[0];
    if &got[0] != want {
        return Err(format!("step {step}: expected `{want}`, got `{}`", got[0]));
    }
    Ok(())
}

/// The action of the last keymap entry that decided `step` (the report's
/// last `keymap:` or `multitap:` line), if any did.
fn deciding_action(step: &probe::StepReport) -> Option<&str> {
    step.lines.iter().rev().find_map(|l| l.action.as_deref())
}

fn all_cases() -> Vec<Case> {
    let files = manifest();
    let mut all = Vec::new();
    for (name, count) in &files {
        let cases = cases::read(&dir().join(name));
        assert_eq!(cases.len(), *count, "{name}: MANIFEST count");
        all.extend(cases);
    }
    all
}

#[test]
fn every_inventory_case_passes() {
    let cases = all_cases();
    let xfail = expected_failures();
    let ids: std::collections::BTreeSet<&str> = cases.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids.len(), cases.len(), "case ids are unique");
    for id in xfail.keys() {
        assert!(
            ids.contains(id.as_str()),
            "expected-failures.txt names no case `{id}`"
        );
    }
    let mut failures = Vec::new();
    let mut fixed = Vec::new();
    for c in &cases {
        match (play(c), xfail.get(&c.id)) {
            (Ok(()), None) | (Err(_), Some(_)) => {}
            (Ok(()), Some(why)) => fixed.push(format!("{} ({why})", c.id)),
            (Err(e), None) => failures.push(format!("{} at {}: {e}", c.id, c.at)),
        }
    }
    assert!(
        failures.is_empty() && fixed.is_empty(),
        "{} of {} inventory cases failed:\n\n{}\n\n{} expected failures now pass; take them off \
         tests/inventory/expected-failures.txt:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n\n"),
        fixed.len(),
        fixed.join("\n")
    );
}

#[test]
fn the_case_files_cover_every_inventory_file() {
    // Every inventory table file has a case file, and none is empty.
    let files = manifest();
    assert!(files.len() >= 28, "{files:?}");
    assert!(files.values().all(|&n| n > 0), "{files:?}");
    assert!(Path::new(&dir().join("expected-failures.txt")).exists());
}
