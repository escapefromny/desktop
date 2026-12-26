//! The shipped tree (`keys/` of the configs repo) passes `cabbie check`,
//! states its format version in every file, and keeps the file layout
//! keys-defaults.md (Ordering) fixes. The file names are a stable
//! interface: a user replaces a shipped file by creating one of the same
//! name (keys-defaults.md, Interfaces). Also: how tests find the configs
//! repo (`tools/configs_dir.rs`).

#[path = "../../../tools/configs_dir.rs"]
mod configs_dir;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The shipped tree: `$EFNY_CONFIGS_DIR/keys`, else `keys/` of `configs`
/// beside the code repo.
fn defaults() -> PathBuf {
    configs_dir::configs_dir("keys").join("keys")
}

fn check(tree: &Path) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_cabbie"))
        .arg("check")
        .arg(tree)
        .output()
        .expect("failed to run the cabbie binary");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn cabbie_check_passes_on_the_shipped_tree() {
    assert_eq!(check(&defaults()), (Some(0), "ok\n".into(), String::new()));
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

#[test]
fn cabbie_check_fails_on_a_broken_copy_of_the_tree() {
    // The test above would pass on a check that accepts anything.
    let dir = std::env::temp_dir().join(format!("cabbie-defaults-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_tree(&defaults(), &dir);
    let file = dir.join("keymaps/90-general-gui.toml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        format!("{text}\n[[keymap]]\nname = \"broken\"\nwhen = {{ app = \"@no_such_group\" }}\n"),
    )
    .unwrap();
    let (code, out, err) = check(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(code, Some(1), "{out}{err}");
    assert!(err.contains("90-general-gui.toml"), "{err}");
    assert!(err.contains("no_such_group"), "{err}");
}

/// The entries of `dir` in the shipped tree, but the data repo's
/// `FORMAT.md` (documentation, which cabbie never reads: not `.toml`).
fn names(dir: &str) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(defaults().join(dir))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != "FORMAT.md")
        .collect();
    v.sort();
    v
}

#[test]
fn the_shipped_files_are_the_ones_the_spec_orders() {
    // keys-defaults.md, Ordering: every file but modmaps/00-context.toml,
    // which is dropped because cabbie computes context once per focus change.
    let top = names("");
    assert_eq!(top, ["groups.toml", "keymaps", "modmaps", "settings.toml"]);
    assert_eq!(
        names("modmaps"),
        [
            "10-hardware.toml",
            "20-multipurpose.toml",
            "30-capslock.toml",
            "40-roles.toml"
        ]
    );
    assert_eq!(
        names("keymaps"),
        [
            "10-deadkeys.toml",
            "15-option-chars.toml",
            "20-user-hardware.toml",
            "30-apps.toml",
            "35-filemanagers.toml",
            "40-browsers.toml",
            "45-editors.toml",
            "50-dialogs.toml",
            "60-terminals.toml",
            "70-gui-overrides.toml",
            "90-general-gui.toml",
            "99-diagnostics.toml",
        ]
    );
}

#[test]
fn every_shipped_file_states_format_1_first() {
    let mut files = vec![
        defaults().join("settings.toml"),
        defaults().join("groups.toml"),
    ];
    for dir in ["keymaps", "modmaps"] {
        files.extend(names(dir).iter().map(|n| defaults().join(dir).join(n)));
    }
    assert_eq!(files.len(), 18);
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        assert!(
            text.starts_with("format = 1\n"),
            "{} does not start with `format = 1`",
            file.display()
        );
    }
}

#[test]
fn cabbie_check_refuses_a_shipped_file_of_an_unknown_format() {
    let dir = std::env::temp_dir().join(format!("cabbie-format-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_tree(&defaults(), &dir);
    let file = dir.join("modmaps/30-capslock.toml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replacen("format = 1\n", "format = 2\n", 1)).unwrap();
    let tree = check(&dir);
    let one = check(&file);
    let _ = fs::remove_dir_all(&dir);
    let expected = format!(
        "{}:1:10: unsupported format 2; this cabbie reads format 1\n",
        file.display()
    );
    assert_eq!(tree, (Some(1), String::new(), expected.clone()), "the tree");
    assert_eq!(one, (Some(1), String::new(), expected), "the file");
}

// --- where tests find the configs repo ---

/// A code repo root with a sibling `configs` holding `keys/`, in a
/// directory of its own.
struct Repos {
    dir: PathBuf,
}

impl Repos {
    fn new(tag: &str, with_keys: bool) -> Repos {
        let dir = std::env::temp_dir().join(format!("efny-configs-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("code")).unwrap();
        fs::create_dir_all(dir.join("configs")).unwrap();
        if with_keys {
            fs::create_dir_all(dir.join("configs/keys")).unwrap();
        }
        Repos { dir }
    }

    fn code(&self) -> PathBuf {
        self.dir.join("code")
    }
}

impl Drop for Repos {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn unset_the_configs_repo_is_beside_the_code_repo() {
    use configs_dir::{VAR, default_dir, resolve};
    assert_eq!(VAR, "EFNY_CONFIGS_DIR");
    let r = Repos::new("sibling", true);
    assert_eq!(default_dir(&r.code()), r.dir.join("configs"));
    assert_eq!(resolve(None, &r.code(), "keys"), Ok(r.dir.join("configs")));
    // This crate's code root is the workspace root.
    let root = configs_dir::code_root();
    assert!(
        root.join("Cargo.toml").is_file() && root.join("crates/cabbie").is_dir(),
        "{}",
        root.display()
    );
}

#[test]
fn set_the_variable_names_the_configs_repo() {
    let r = Repos::new("set", false);
    let other = r.dir.join("elsewhere");
    fs::create_dir_all(other.join("keys")).unwrap();
    let found = configs_dir::resolve(Some(other.clone().into()), &r.code(), "keys");
    assert_eq!(
        found,
        Ok(other),
        "the sibling (without keys/) is not consulted"
    );
}

#[test]
fn missing_data_is_an_error_naming_the_variable() {
    use configs_dir::resolve;
    let r = Repos::new("missing", false);
    let sibling = r.dir.join("configs");
    let e = resolve(None, &r.code(), "keys").unwrap_err();
    assert_eq!(
        e,
        format!(
            "the configs repo is needed, but {} has no keys/: set EFNY_CONFIGS_DIR to its checkout (unset, it is {})",
            sibling.display(),
            sibling.display()
        )
    );
    let nowhere = r.dir.join("nowhere");
    let e = resolve(Some(nowhere.clone().into()), &r.code(), "keys").unwrap_err();
    assert!(
        e.contains(&format!("{} has no keys/", nowhere.display()))
            && e.contains("EFNY_CONFIGS_DIR"),
        "{e}"
    );
    let e = resolve(Some("".into()), &r.code(), "keys").unwrap_err();
    assert!(e.starts_with("EFNY_CONFIGS_DIR is set but empty"), "{e}");
    let e = resolve(Some("configs".into()), &r.code(), "keys").unwrap_err();
    assert_eq!(e, "EFNY_CONFIGS_DIR must be an absolute path: configs");
    // keys/ must be a directory.
    fs::write(sibling.join("keys"), "").unwrap();
    assert!(resolve(None, &r.code(), "keys").is_err());
}
