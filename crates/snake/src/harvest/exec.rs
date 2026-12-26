//! From a desktop entry's `Exec`/`TryExec` to the app's ELF binary.

use super::desktop::DesktopEntry;
use super::elf::ELF_MAGIC;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Why an app's binary cannot be harvested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsupported {
    Flatpak(String),
    Snap(PathBuf),
    /// A shell command or a script (`#!`) rather than the app itself.
    Wrapper(String),
    NotElf(PathBuf),
}

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unsupported::Flatpak(id) => write!(f, "unsupported: flatpak app ({id})"),
            Unsupported::Snap(p) => write!(f, "unsupported: snap app ({})", p.display()),
            Unsupported::Wrapper(w) => write!(f, "unsupported: wrapper, not the app binary ({w})"),
            Unsupported::NotElf(p) => write!(f, "unsupported: not an ELF binary ({})", p.display()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecError {
    NoExec,
    BadQuoting(String),
    NotFound(String),
    Unsupported(Unsupported),
}

impl std::fmt::Display for ExecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecError::NoExec => f.write_str("no Exec or TryExec key"),
            ExecError::BadQuoting(e) => write!(f, "malformed Exec: {e}"),
            ExecError::NotFound(p) => write!(f, "binary not found: {p}"),
            ExecError::Unsupported(u) => write!(f, "{u}"),
        }
    }
}

/// Split an `Exec` value into arguments with the desktop-entry quoting rules.
pub fn tokenize(exec: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                has = true;
                loop {
                    match chars.next() {
                        None => return Err("unterminated quote".into()),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(e @ ('"' | '`' | '$' | '\\')) => cur.push(e),
                            Some(o) => {
                                cur.push('\\');
                                cur.push(o);
                            }
                            None => return Err("unterminated quote".into()),
                        },
                        Some(o) => cur.push(o),
                    }
                }
            }
            ' ' | '\t' | '\n' => {
                if has {
                    args.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            o => {
                cur.push(o);
                has = true;
            }
        }
    }
    if has {
        args.push(cur);
    }
    Ok(args)
}

fn basename(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// The program an `Exec` line runs, skipping `env` and its assignments.
/// Field codes and arguments after the program are irrelevant here.
pub fn program(args: &[String]) -> Result<String, ExecError> {
    let mut i = 0;
    if args.first().map(|a| basename(a)) == Some("env") {
        i = 1;
        while let Some(a) = args.get(i) {
            match a.as_str() {
                "-u" | "--unset" | "-C" | "--chdir" => i += 2,
                "--" => {
                    i += 1;
                    break;
                }
                "-S" | "--split-string" => return Err(ExecError::Unsupported(Unsupported::Wrapper("env -S".into()))),
                s if s.starts_with('-') || s.contains('=') => i += 1,
                _ => break,
            }
        }
        while args.get(i).is_some_and(|a| a.contains('=') && !a.starts_with('/')) {
            i += 1;
        }
    }
    let prog = args.get(i).ok_or(ExecError::NoExec)?;
    match basename(prog) {
        "flatpak" => Err(ExecError::Unsupported(Unsupported::Flatpak(args[i + 1..].join(" ")))),
        "sh" | "bash" | "dash" | "zsh" => Err(ExecError::Unsupported(Unsupported::Wrapper(args[i..].join(" ")))),
        _ if prog.starts_with('%') => Err(ExecError::NoExec),
        _ => Ok(prog.clone()),
    }
}

fn is_executable(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Resolve a program name through `path_dirs` (or as given when it has a '/').
pub fn resolve_program(name: &str, path_dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return (p.is_absolute() && is_executable(&p)).then_some(p);
    }
    path_dirs.iter().map(|d| d.join(name)).find(|p| is_executable(p))
}

/// Check the file is an ELF binary (following symlinks), and not a snap.
pub fn check_binary(path: &Path) -> Result<PathBuf, Unsupported> {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if path.starts_with("/snap/") || real.starts_with("/snap/") || real.file_name().is_some_and(|n| n == "snap") {
        return Err(Unsupported::Snap(path.to_path_buf()));
    }
    let mut head = [0u8; 4];
    let n = std::fs::File::open(&real).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    if n >= 4 && &head == ELF_MAGIC {
        Ok(real)
    } else if n >= 2 && &head[..2] == b"#!" {
        Err(Unsupported::Wrapper(format!("script {}", path.display())))
    } else {
        Err(Unsupported::NotElf(path.to_path_buf()))
    }
}

/// The app's ELF binary for a desktop entry: `Exec`'s program, else
/// `TryExec`, resolved through `path_dirs`. When `Exec` is unusable (a
/// shell wrapper, bad quoting, no program) `TryExec` is still tried, and
/// `Exec`'s problem is reported only if nothing is found.
pub fn find_binary(entry: &DesktopEntry, path_dirs: &[PathBuf]) -> Result<PathBuf, ExecError> {
    if let Some(app) = &entry.flatpak {
        return Err(ExecError::Unsupported(Unsupported::Flatpak(app.clone())));
    }
    let mut candidates = Vec::new();
    let mut problem: Option<ExecError> = None;
    if let Some(exec) = &entry.exec {
        match tokenize(exec).map_err(ExecError::BadQuoting).and_then(|args| program(&args)) {
            Ok(p) => candidates.push(p),
            Err(ExecError::NoExec) => {}
            Err(e) => problem = Some(e),
        }
    }
    if let Some(t) = entry.try_exec.as_ref().filter(|t| !t.trim().is_empty()) {
        candidates.push(t.trim().to_string());
    }
    for c in &candidates {
        let Some(path) = resolve_program(c, path_dirs) else { continue };
        match check_binary(&path) {
            Ok(real) => return Ok(real),
            Err(u) => {
                problem.get_or_insert(ExecError::Unsupported(u));
            }
        }
    }
    Err(match problem {
        Some(e) => e,
        None if candidates.is_empty() => ExecError::NoExec,
        None => ExecError::NotFound(candidates.join(", ")),
    })
}
