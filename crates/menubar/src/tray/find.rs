//! Finds whose icons are at a path. Of the two GNOME extensions that keep a
//! registry, one lists an app that gave only a path by that path alone, and
//! not whose it is. So everyone on the bus is asked for an icon there.
use std::collections::HashMap;

use zbus::blocking::{fdo::DBusProxy, Connection};

use super::ITEM;
use crate::props;

/// By path, the entries for it, each with whose it is.
#[derive(Debug, Default)]
pub struct Found(HashMap<String, Vec<String>>);

/// An entry that is only a path.
fn bare(name: &str) -> bool {
    name.starts_with('/')
}

impl Found {
    /// The app `name` left the bus.
    pub fn left(&mut self, name: &str) {
        for entries in self.0.values_mut() {
            entries.retain(|e| super::split(e).0 != name);
        }
    }

    /// `names` with whose they are, and whether some could not be found.
    pub fn complete(&mut self, bus: &Connection, names: Vec<String>) -> (Vec<String>, bool) {
        let mut wanted: HashMap<&str, usize> = HashMap::new();
        for name in names.iter().filter(|n| bare(n)) {
            *wanted.entry(name).or_default() += 1;
        }
        self.0.retain(|path, _| wanted.contains_key(path.as_str()));
        // As many as are listed are the ones from before.
        let short = |found: &Found| -> Vec<String> {
            wanted.iter().filter(|(p, n)| found.0.get(**p).map_or(0, Vec::len) != **n).map(|(p, _)| (*p).to_string()).collect()
        };
        let missing = short(self);
        if !missing.is_empty() {
            let mut new = search(bus, &missing);
            for path in missing {
                let entries = new.remove(&path).unwrap_or_default();
                self.0.insert(path, entries);
            }
        }
        let lost = wanted.iter().any(|(p, n)| self.0.get(*p).map_or(0, Vec::len) < *n);
        let mut out: Vec<String> = vec![];
        for name in names {
            if !bare(&name) {
                out.push(name);
            } else if let Some(next) = self.0.get(&name).and_then(|all| all.iter().find(|e| !out.contains(e))) {
                out.push(next.clone());
            }
        }
        (out, lost)
    }
}

/// Asks everyone at once: many never answer, and each is waited for as long
/// as `bus` waits.
fn search(bus: &Connection, paths: &[String]) -> HashMap<String, Vec<String>> {
    let names = DBusProxy::new(bus).and_then(|b| Ok(b.list_names()?)).unwrap_or_default();
    let everyone: Vec<String> = names.iter().map(ToString::to_string).filter(|n| n.starts_with(':')).collect();
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    std::thread::scope(|threads| {
        let asked: Vec<_> = everyone.iter().map(|app| threads.spawn(move || (app, has(bus, app, paths)))).collect();
        for (app, paths) in asked.into_iter().filter_map(|t| t.join().ok()) {
            for path in paths {
                found.entry(path.clone()).or_default().push(format!("{app}{path}"));
            }
        }
    });
    found
}

/// Those of `paths` that `app` has an icon at.
fn has<'a>(bus: &Connection, app: &str, paths: &'a [String]) -> Vec<&'a String> {
    let mut has = vec![];
    for path in paths {
        match props::all(bus, app, path, ITEM) {
            Ok(all) if !all.is_empty() => has.push(path),
            // It does not have it, but may have another.
            Ok(_) | Err(zbus::Error::MethodError(..)) => {}
            // It does not answer at all.
            Err(_) => break,
        }
    }
    has
}
