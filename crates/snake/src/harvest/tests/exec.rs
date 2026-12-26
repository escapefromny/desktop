use super::support::{write_exe, ElfBuilder};
use crate::harvest::desktop::DesktopEntry;
use crate::harvest::exec::*;
use std::path::PathBuf;

fn toks(s: &str) -> Vec<String> {
    tokenize(s).unwrap()
}

#[test]
fn tokenizes_with_desktop_quoting() {
    assert_eq!(toks("app --flag %U"), ["app", "--flag", "%U"]);
    assert_eq!(toks("  app   a\tb  "), ["app", "a", "b"]);
    assert_eq!(toks(r#""/opt/My App/bin/app" "a b" """#), ["/opt/My App/bin/app", "a b", ""]);
    assert_eq!(toks(r#""q\"uote" "\$x" "\`y" "back\\slash" "\n""#), [r#"q"uote"#, "$x", "`y", r"back\slash", r"\n"]);
    assert_eq!(toks(r#"pre"fix"post"#), ["prefixpost"]);
    assert_eq!(toks(""), Vec::<String>::new());
    assert!(tokenize(r#""open"#).is_err());
    assert!(tokenize(r#""open\"#).is_err());
}

fn prog(s: &str) -> Result<String, ExecError> {
    program(&toks(s))
}

#[test]
fn finds_the_program_past_env_and_ignores_arguments() {
    assert_eq!(prog("gnome-text-editor %U").unwrap(), "gnome-text-editor");
    assert_eq!(prog("/usr/bin/app --new-window").unwrap(), "/usr/bin/app");
    assert_eq!(prog("env GDK_BACKEND=x11 FOO=bar app %F").unwrap(), "app");
    assert_eq!(prog("/usr/bin/env -i -u NAME -C /tmp A=1 -- app").unwrap(), "app");
    assert_eq!(prog("env --unset=X app").unwrap(), "app");
    assert_eq!(prog("env -- B=2 app").unwrap(), "app");
    assert_eq!(prog("env /usr/bin/app").unwrap(), "/usr/bin/app");
    assert_eq!(prog(""), Err(ExecError::NoExec));
    assert_eq!(prog("env A=1"), Err(ExecError::NoExec));
    assert_eq!(prog("%U"), Err(ExecError::NoExec));
}

#[test]
fn flatpak_shells_and_split_strings_are_unsupported() {
    assert!(matches!(prog("/usr/bin/flatpak run --branch=stable org.x.Y @@u %U @@"), Err(ExecError::Unsupported(Unsupported::Flatpak(_)))));
    assert!(matches!(prog("sh -c \"app --x\""), Err(ExecError::Unsupported(Unsupported::Wrapper(_)))));
    assert!(matches!(prog("env A=1 bash -c app"), Err(ExecError::Unsupported(Unsupported::Wrapper(_)))));
    assert!(matches!(prog("env -S 'a b'"), Err(ExecError::Unsupported(Unsupported::Wrapper(_)))));
}

struct Bins {
    _dir: tempfile::TempDir,
    bin: PathBuf,
    other: PathBuf,
}

fn bins() -> Bins {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    let other = dir.path().join("other");
    write_exe(&bin.join("real-app"), &ElfBuilder::new().build());
    write_exe(&bin.join("script-app"), b"#!/bin/sh\nexec real-app \"$@\"\n");
    write_exe(&bin.join("data-app"), b"MZ not elf");
    std::fs::write(bin.join("not-executable"), ElfBuilder::new().build()).unwrap();
    std::os::unix::fs::symlink(bin.join("real-app"), bin.join("linked-app")).unwrap();
    write_exe(&other.join("real-app"), &ElfBuilder::new().build_id(&[1]).build());
    Bins { _dir: dir, bin, other }
}

fn entry(exec: Option<&str>, try_exec: Option<&str>) -> DesktopEntry {
    DesktopEntry { exec: exec.map(String::from), try_exec: try_exec.map(String::from), ..Default::default() }
}

#[test]
fn resolves_through_path_in_order() {
    let b = bins();
    let path = vec![b.bin.clone(), b.other.clone()];
    assert_eq!(resolve_program("real-app", &path), Some(b.bin.join("real-app")));
    assert_eq!(resolve_program("real-app", &[b.other.clone(), b.bin.clone()]), Some(b.other.join("real-app")));
    assert_eq!(resolve_program("not-executable", &path), None);
    assert_eq!(resolve_program("missing", &path), None);
    let abs = b.other.join("real-app");
    assert_eq!(resolve_program(abs.to_str().unwrap(), &[]), Some(abs));
    assert_eq!(resolve_program("rel/real-app", &path), None);
}

#[test]
fn finds_the_elf_binary_for_an_entry() {
    let b = bins();
    let path = vec![b.bin.clone()];
    let canon = |p: PathBuf| std::fs::canonicalize(p).unwrap();
    assert_eq!(find_binary(&entry(Some("env X=1 real-app %U"), None), &path), Ok(canon(b.bin.join("real-app"))));
    assert_eq!(find_binary(&entry(Some("linked-app"), None), &path), Ok(canon(b.bin.join("real-app"))), "symlinks resolve");
    assert_eq!(find_binary(&entry(None, Some("real-app")), &path), Ok(canon(b.bin.join("real-app"))), "TryExec alone");
    assert_eq!(find_binary(&entry(Some("script-app"), Some("real-app")), &path), Ok(canon(b.bin.join("real-app"))), "TryExec when Exec is a script");
    assert!(matches!(find_binary(&entry(Some("script-app"), None), &path), Err(ExecError::Unsupported(Unsupported::Wrapper(_)))));
    assert!(matches!(find_binary(&entry(Some("data-app"), None), &path), Err(ExecError::Unsupported(Unsupported::NotElf(_)))));
    assert_eq!(find_binary(&entry(Some("missing --x"), Some("  ")), &path), Err(ExecError::NotFound("missing".into())));
    assert_eq!(find_binary(&entry(None, None), &path), Err(ExecError::NoExec));
    assert!(matches!(find_binary(&entry(Some("\"bad"), None), &path), Err(ExecError::BadQuoting(_))));
    let flat = DesktopEntry { flatpak: Some("org.x.Y".into()), ..entry(Some("real-app"), None) };
    assert_eq!(find_binary(&flat, &path), Err(ExecError::Unsupported(Unsupported::Flatpak("org.x.Y".into()))));
}

#[test]
fn snap_launchers_are_unsupported() {
    assert!(matches!(check_binary(std::path::Path::new("/snap/bin/firefox")), Err(Unsupported::Snap(_))));
}

#[test]
fn error_messages_say_unsupported() {
    let msg = ExecError::Unsupported(Unsupported::Flatpak("org.x.Y".into())).to_string();
    assert_eq!(msg, "unsupported: flatpak app (org.x.Y)");
    assert!(ExecError::Unsupported(Unsupported::Wrapper("script /x".into())).to_string().starts_with("unsupported: wrapper"));
    assert!(ExecError::Unsupported(Unsupported::NotElf("/x".into())).to_string().contains("not an ELF"));
    assert!(ExecError::Unsupported(Unsupported::Snap("/snap/bin/x".into())).to_string().contains("snap"));
    assert_eq!(ExecError::NoExec.to_string(), "no Exec or TryExec key");
    assert!(ExecError::NotFound("x".into()).to_string().contains("not found"));
    assert!(ExecError::BadQuoting("q".into()).to_string().contains("malformed"));
}

/// H1-7: an unusable Exec (a shell wrapper, bare `env`, bad quoting) no
/// longer stops TryExec from being tried; its problem is kept for when
/// nothing is found.
#[test]
fn try_exec_is_tried_when_exec_is_unusable() {
    let b = bins();
    let path = vec![b.bin.clone()];
    let real = Ok(std::fs::canonicalize(b.bin.join("real-app")).unwrap());
    assert_eq!(find_binary(&entry(Some("sh -c \"real-app %U\""), Some("real-app")), &path), real);
    assert_eq!(find_binary(&entry(Some("env"), Some("real-app")), &path), real);
    assert_eq!(find_binary(&entry(Some("\"bad"), Some("real-app")), &path), real);
    assert_eq!(find_binary(&entry(Some("flatpak run org.x.Y"), Some("real-app")), &path), real);
    let wrapper = find_binary(&entry(Some("sh -c \"real-app %U\""), Some("missing")), &path);
    assert_eq!(wrapper, Err(ExecError::Unsupported(Unsupported::Wrapper("sh -c real-app %U".into()))));
    let quoting = find_binary(&entry(Some("\"bad"), Some("script-app")), &path);
    assert!(matches!(quoting, Err(ExecError::BadQuoting(_))), "Exec's problem comes first: {quoting:?}");
    assert_eq!(find_binary(&entry(Some("env"), Some("missing")), &path), Err(ExecError::NotFound("missing".into())));
    assert_eq!(find_binary(&entry(Some("env"), None), &path), Err(ExecError::NoExec));
    assert_eq!(find_binary(&entry(Some("%U"), None), &path), Err(ExecError::NoExec));
}

/// H1-10: with PATH unset (`env -i`, a minimal daemon environment) the
/// search falls back to execvp's default path instead of finding nothing.
#[test]
fn unset_or_empty_path_means_the_default_path() {
    use crate::harvest::{path_dirs, DEFAULT_PATH};
    let default: Vec<PathBuf> = ["/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from).to_vec();
    assert_eq!(DEFAULT_PATH, "/usr/local/bin:/usr/bin:/bin");
    assert_eq!(path_dirs(None), default);
    assert_eq!(path_dirs(Some(String::new())), default);
    assert_eq!(path_dirs(Some("/a:rel::/b".into())), [PathBuf::from("/a"), PathBuf::from("/b")]);
}
