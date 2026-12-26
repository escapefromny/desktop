use super::*;

fn no_roots() -> Vec<PathBuf> {
    vec![PathBuf::from("/nonexistent/cabbie-test-root")]
}

fn roots(root: &Path) -> Roots {
    Roots {
        sys: root.join("sys"),
        dev: root.join("dev"),
    }
}

/// Adds `eventN` to the tree as a PC keyboard on the i8042 bus: letter
/// keys and Enter, as sysfs shows them.
fn keyboard(root: &Path, event: &str, name: &str) {
    let input = root.join("sys/devices/platform/i8042/serio0/input/input3");
    let event_dir = input.join(event);
    std::fs::create_dir_all(event_dir.clone()).unwrap();
    std::fs::create_dir_all(input.join("id")).unwrap();
    std::fs::create_dir_all(input.join("capabilities")).unwrap();
    std::fs::write(input.join("name"), format!("{name}\n")).unwrap();
    for (file, value) in [
        ("bustype", "0011"),
        ("vendor", "0001"),
        ("product", "0001"),
        ("version", "ab41"),
    ] {
        std::fs::write(input.join("id").join(file), format!("{value}\n")).unwrap();
    }
    // KEY_ENTER (28) and the letters (16-25, 30-38, 44-50), in one word.
    let keys: u64 = [28u32]
        .into_iter()
        .chain(16..=25)
        .chain(30..=38)
        .chain(44..=50)
        .fold(0, |w, k| w | 1 << k);
    std::fs::write(input.join("capabilities/ev"), "3\n").unwrap();
    std::fs::write(input.join("capabilities/key"), format!("{keys:x}\n")).unwrap();
    std::os::unix::fs::symlink(&input, event_dir.join("device")).unwrap();
    std::os::unix::fs::symlink(&event_dir, root.join("sys/class/input").join(event)).unwrap();
    std::fs::write(root.join("dev/input").join(event), "").unwrap();
}

/// The `type:` lines `cabbie devices` prints for the tree at `root`, with
/// `runtime` as its runtime.toml, and what it wrote to stderr.
fn types(root: &Path, runtime: Option<&Path>) -> (Vec<String>, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        run_with(&no_roots(), &roots(root), runtime, &mut out, &mut err),
        0
    );
    let out = String::from_utf8(out).unwrap();
    let types = out
        .lines()
        .filter(|l| l.starts_with("  type: "))
        .map(str::to_owned)
        .collect();
    (types, String::from_utf8(err).unwrap())
}

const LABEL: &str = "  type: apple (PC keyboard, by pc_layout)";
const POSITION: &str = "  type: windows (PC keyboard, by pc_layout)";

#[test]
fn runtime_settings_are_layered_over_the_config_as_serve_does() {
    let root = tree("runtime");
    keyboard(&root, "event3", "AT Translated Set 2 keyboard");
    let runtime = root.join("state/cabbie/runtime.toml");
    std::fs::create_dir_all(runtime.parent().unwrap()).unwrap();
    let text = "[settings]\npc_layout = \"position\"\n";
    std::fs::write(&runtime, text).unwrap();
    let before = std::fs::metadata(&runtime).unwrap().modified().unwrap();
    let (with, err) = types(&root, Some(&runtime));
    let (without, _) = types(&root, None);
    // Read, never written.
    let after = std::fs::metadata(&runtime).unwrap().modified().unwrap();
    let kept = std::fs::read_to_string(&runtime).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(with, [POSITION]);
    assert_eq!(without, [LABEL]);
    assert_eq!(err, "");
    assert_eq!((kept.as_str(), after), (text, before));
}

#[test]
fn a_missing_runtime_file_is_the_config_alone_and_is_not_created() {
    let root = tree("noruntime");
    keyboard(&root, "event3", "AT Translated Set 2 keyboard");
    let runtime = root.join("state/cabbie/runtime.toml");
    let (got, err) = types(&root, Some(&runtime));
    let created = root.join("state").exists();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(got, [LABEL]);
    assert_eq!(err, "");
    assert!(!created);
}

#[test]
fn a_bad_runtime_file_is_reported_and_its_good_entries_still_apply() {
    let root = tree("badruntime");
    keyboard(&root, "event3", "AT Translated Set 2 keyboard");
    let runtime = root.join("runtime.toml");
    std::fs::write(&runtime, "[settings]\npc_layout = \"position\"\nnope = 1\n").unwrap();
    let (got, err) = types(&root, Some(&runtime));
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(got, [POSITION]);
    assert!(err.starts_with("cabbie devices: "), "{err}");
    assert!(err.contains("runtime.toml: ignored "), "{err}");
}

#[test]
fn a_runtime_type_override_reaches_every_keyboard() {
    let root = tree("override");
    keyboard(&root, "event3", "AT Translated Set 2 keyboard");
    let runtime = root.join("runtime.toml");
    std::fs::write(&runtime, "[settings]\nkbtype_override = \"ibm\"\n").unwrap();
    let (got, _) = types(&root, Some(&runtime));
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(got.len(), 1);
    assert!(got[0].starts_with("  type: ibm ("), "{got:?}");
}

fn tree(tag: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("cabbie-devices-cmd-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("dev/input")).unwrap();
    std::fs::create_dir_all(root.join("sys/class/input")).unwrap();
    root
}

#[test]
fn an_empty_machine_says_so() {
    let root = tree("empty");
    let sys = Roots {
        sys: root.join("sys"),
        dev: root.join("dev"),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(run_with(&no_roots(), &sys, None, &mut out, &mut err), 0);
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), "no input devices\n");
    assert!(err.is_empty());
}

#[test]
fn a_missing_input_directory_fails() {
    let root = tree("missing");
    std::fs::remove_dir_all(root.join("dev/input")).unwrap();
    let sys = Roots {
        sys: root.join("sys"),
        dev: root.join("dev"),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        run_with(&no_roots(), &sys, None, &mut out, &mut err),
        crate::EXIT_FAILURE
    );
    std::fs::remove_dir_all(&root).unwrap();
    let text = String::from_utf8(err).unwrap();
    assert!(text.starts_with("cabbie devices: cannot list "), "{text}");
}

#[test]
fn an_unreadable_device_is_reported_on_stderr() {
    let root = tree("unreadable");
    std::fs::write(root.join("dev/input/event3"), "").unwrap();
    let sys = Roots {
        sys: root.join("sys"),
        dev: root.join("dev"),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(run_with(&no_roots(), &sys, None, &mut out, &mut err), 0);
    std::fs::remove_dir_all(&root).unwrap();
    assert!(out.is_empty());
    let text = String::from_utf8(err).unwrap();
    assert!(
        text.starts_with("event3: cannot read its sysfs attributes: "),
        "{text}"
    );
}

#[test]
fn an_invalid_config_fails_with_its_errors() {
    let root = tree("badcfg");
    std::fs::write(root.join("settings.toml"), "nope = 1\n").unwrap();
    let sys = Roots {
        sys: root.join("sys"),
        dev: root.join("dev"),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = run_with(std::slice::from_ref(&root), &sys, None, &mut out, &mut err);
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(status, crate::EXIT_FAILURE);
    assert!(
        String::from_utf8(err)
            .unwrap()
            .contains("unknown key `nope`")
    );
}
