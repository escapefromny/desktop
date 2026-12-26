//! `cabbie test` arguments. Values are kept as typed; [`crate::probe`]
//! checks them against the engine's vocabulary.

use std::ffi::OsString;

use super::{Command, ParseError, into_string, is_help, unexpected};

/// Arguments to `cabbie test`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TestArgs {
    pub app: String,
    pub app_id: Option<String>,
    pub title: Option<String>,
    pub kbtype: Option<String>,
    pub device: Option<String>,
    pub desktop: Option<String>,
    pub distro: Option<String>,
    pub desktop_version: Option<String>,
    pub numlock: Option<String>,
    pub capslock: Option<String>,
    pub taps: Option<String>,
    /// `--setting`, in order.
    pub settings: Vec<String>,
    /// `--feature`, in order.
    pub features: Vec<String>,
    /// `--state`, in order.
    pub states: Vec<String>,
    /// The combos, played in order.
    pub steps: Vec<String>,
}

/// Where a flag's value goes.
enum Slot<'a> {
    Once(&'a mut Option<String>),
    Many(&'a mut Vec<String>),
}

impl TestArgs {
    fn slot(&mut self, flag: &str) -> Option<(Slot<'_>, &'static str)> {
        let once = |s, f| Some((Slot::Once(s), f));
        let many = |s, f| Some((Slot::Many(s), f));
        match flag {
            "--app-id" => once(&mut self.app_id, "--app-id"),
            "--title" => once(&mut self.title, "--title"),
            "--kbtype" => once(&mut self.kbtype, "--kbtype"),
            "--device" => once(&mut self.device, "--device"),
            "--desktop" => once(&mut self.desktop, "--desktop"),
            "--distro" => once(&mut self.distro, "--distro"),
            "--desktop-version" => once(&mut self.desktop_version, "--desktop-version"),
            "--numlock" => once(&mut self.numlock, "--numlock"),
            "--capslock" => once(&mut self.capslock, "--capslock"),
            "--taps" => once(&mut self.taps, "--taps"),
            "--setting" => many(&mut self.settings, "--setting"),
            "--feature" => many(&mut self.features, "--feature"),
            "--state" => many(&mut self.states, "--state"),
            _ => None,
        }
    }
}

pub(super) fn parse_test(mut args: impl Iterator<Item = OsString>) -> Result<Command, ParseError> {
    let mut t = TestArgs::default();
    let mut app = None;
    while let Some(arg) = args.next() {
        let arg = into_string(arg)?;
        if is_help(&arg) {
            return Ok(Command::Help);
        }
        let (slot, flag) = if arg == "--app" {
            (Slot::Once(&mut app), "--app")
        } else if let Some(found) = t.slot(&arg) {
            found
        } else if arg.starts_with('-') {
            return Err(unexpected("test", &arg));
        } else {
            t.steps.push(arg);
            continue;
        };
        let value = into_string(args.next().ok_or(ParseError::MissingValue { flag })?)?;
        match slot {
            Slot::Once(s) if s.is_some() => return Err(ParseError::DuplicateFlag { flag }),
            Slot::Once(s) => *s = Some(value),
            Slot::Many(v) => v.push(value),
        }
    }
    t.app = app.ok_or(ParseError::MissingRequired {
        command: "test",
        what: "`--app <class>`",
    })?;
    if t.steps.is_empty() {
        return Err(ParseError::MissingRequired {
            command: "test",
            what: "a combo",
        });
    }
    Ok(Command::Test(Box::new(t)))
}
