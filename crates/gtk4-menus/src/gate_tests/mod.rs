use super::*;
use std::collections::HashMap;

fn id(exe: &str, argv: &[&str]) -> Identity {
    Identity {
        exe: PathBuf::from(exe),
        argv: argv.iter().map(|s| s.to_string()).collect(),
    }
}

/// `decide` with a fixed environment and set of existing files.
fn run(env: &[(&str, &str)], files: &[&str], identity: Option<&Identity>) -> Decision {
    let env: HashMap<String, OsString> = env
        .iter()
        .map(|(k, v)| (k.to_string(), OsString::from(v)))
        .collect();
    let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    decide(
        &|k| env.get(k).cloned(),
        &|p| files.iter().any(|f| f == p),
        identity,
    )
}

const HOME: (&str, &str) = ("HOME", "/home/u");

fn app() -> Identity {
    id("/usr/bin/gnome-text-editor", &["gnome-text-editor"])
}

mod deny;
mod kill;
