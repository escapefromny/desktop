//! Finds running keyboard-sharing processes by scanning a proc filesystem.
//!
//! The root is injectable so tests scan fixture trees. Only `<pid>/cmdline`
//! (and `<pid>/cwd`, to resolve a relative `--log` path) is read.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::product::{self, BinaryKind, Product, Role};

/// A running core process of a supported product.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KvmProcess {
    pub pid: u32,
    pub product: Product,
    /// The role its binary name or arguments state, if they state one.
    pub role: Option<Role>,
    /// The log file named by a `--log` / `-l` argument, made absolute.
    pub log_arg: Option<PathBuf>,
}

/// Lists every supported core process under `proc_root`, ordered by pid.
///
/// Fails only when `proc_root` itself cannot be read; a process that
/// vanishes or hides its details mid-scan is skipped.
pub fn scan(proc_root: &Path) -> io::Result<Vec<KvmProcess>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(proc_root)? {
        let Ok(entry) = entry else { continue };
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let dir = entry.path();
        let Ok(raw) = fs::read(dir.join("cmdline")) else {
            continue;
        };
        if let Some(process) = parse(pid, &raw, &dir) {
            found.push(process);
        }
    }
    found.sort_by_key(|p| p.pid);
    Ok(found)
}

fn parse(pid: u32, raw: &[u8], dir: &Path) -> Option<KvmProcess> {
    let args: Vec<String> = raw
        .split(|&b| b == 0)
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    let last = args.iter().rposition(|a| !a.is_empty())?;
    let args = &args[..=last];
    let exe = Path::new(&args[0]).file_name()?.to_str()?;
    let (product, kind) = product::binary(exe)?;
    let role = match kind {
        BinaryKind::Fixed(role) => Some(role),
        BinaryKind::ModeArgument => mode_argument(&args[1..]),
    };
    let log_arg = log_argument(&args[1..]).and_then(|log| absolute(log, dir));
    Some(KvmProcess {
        pid,
        product,
        role,
        log_arg,
    })
}

fn mode(arg: &str) -> Option<Role> {
    if arg.eq_ignore_ascii_case("server") {
        Some(Role::Server)
    } else if arg.eq_ignore_ascii_case("client") {
        Some(Role::Client)
    } else {
        None
    }
}

/// The core's mode is its first positional argument, which the GUIs pass
/// first. If something else comes first, any lone mode word decides, and
/// both words together decide nothing.
fn mode_argument(args: &[String]) -> Option<Role> {
    if let Some(role) = args.first().and_then(|a| mode(a)) {
        return Some(role);
    }
    let mut roles = args.iter().filter_map(|a| mode(a));
    let first = roles.next()?;
    roles.all(|r| r == first).then_some(first)
}

fn log_argument(args: &[String]) -> Option<String> {
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let value = if arg == "--log" || arg == "-l" {
            it.next().cloned()
        } else {
            arg.strip_prefix("--log=").map(str::to_owned)
        };
        if let Some(value) = value {
            let value = value.trim_matches('"');
            return (!value.is_empty()).then(|| value.to_owned());
        }
    }
    None
}

fn absolute(log: String, dir: &Path) -> Option<PathBuf> {
    let path = PathBuf::from(log);
    if path.is_absolute() {
        return Some(path);
    }
    let cwd = fs::read_link(dir.join("cwd")).ok()?;
    cwd.is_absolute().then(|| cwd.join(path))
}

#[cfg(test)]
#[path = "procfs_tests.rs"]
mod tests;
