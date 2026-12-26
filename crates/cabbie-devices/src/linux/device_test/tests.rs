use super::*;

use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;

/// A file that exists for the life of the value, under a per-test name in
/// the system temp dir, removed on drop.
struct TempFile(PathBuf);

impl TempFile {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "cabbie-device-test-guard-{}-{tag}",
            std::process::id()
        ));
        fs::write(&path, "rule\n").expect("create temp rule");
        TempFile(path)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn missing_path(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "cabbie-device-test-guard-{}-{tag}-missing",
        std::process::id()
    ))
}

#[test]
fn runs_when_env_is_one_and_rule_exists() {
    let rule = TempFile::new("ok");
    assert_eq!(check(Some(OsStr::new("1")), &rule.0), Ok(()));
}

#[test]
fn skips_when_env_is_unset_even_if_rule_exists() {
    let rule = TempFile::new("unset");
    assert_eq!(check(None, &rule.0), Err(Skip::EnvUnset));
}

#[test]
fn skips_when_env_is_anything_but_one() {
    let rule = TempFile::new("values");
    for value in ["", "0", "true", "yes", " 1", "1 ", "01", "11", "1\n"] {
        assert_eq!(
            check(Some(OsStr::new(value)), &rule.0),
            Err(Skip::EnvNotOne(value.to_owned())),
            "{value:?}"
        );
    }
}

#[test]
fn skips_when_env_is_not_utf8() {
    let rule = TempFile::new("utf8");
    let value = OsString::from_vec(vec![b'1', 0xff]);
    assert_eq!(
        check(Some(&value), &rule.0),
        Err(Skip::EnvNotOne("1\u{fffd}".to_owned()))
    );
}

#[test]
fn skips_when_rule_is_missing() {
    let rule = missing_path("rule");
    assert_eq!(
        check(Some(OsStr::new("1")), &rule),
        Err(Skip::RuleMissing(rule.clone()))
    );
}

#[test]
fn skips_when_rule_is_a_directory() {
    let dir = std::env::temp_dir();
    assert_eq!(
        check(Some(OsStr::new("1")), &dir),
        Err(Skip::RuleMissing(dir.clone()))
    );
}

#[test]
fn env_is_checked_before_the_rule() {
    let rule = missing_path("order");
    assert_eq!(check(None, &rule), Err(Skip::EnvUnset));
    assert_eq!(
        check(Some(OsStr::new("0")), &rule),
        Err(Skip::EnvNotOne("0".to_owned()))
    );
}

#[test]
fn skip_reasons_name_the_cause() {
    assert_eq!(Skip::EnvUnset.to_string(), "CABBIE_DEVICE_TESTS is not set");
    assert_eq!(
        Skip::EnvNotOne("true".to_owned()).to_string(),
        "CABBIE_DEVICE_TESTS is \"true\", not \"1\""
    );
    assert_eq!(
        Skip::RuleMissing(PathBuf::from(IGNORE_RULE)).to_string(),
        "/etc/udev/rules.d/71-cabbie-test-ignore.rules does not exist"
    );
}

#[test]
fn skip_line_starts_with_the_marker_and_names_the_test() {
    let mut out = Vec::new();
    report_skip(&mut out, "device::grabs", &Skip::EnvUnset).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "SKIPPED device test device::grabs: CABBIE_DEVICE_TESTS is not set\n"
    );
}

#[test]
fn constants_match_the_test_plan() {
    assert_eq!(ENV_VAR, "CABBIE_DEVICE_TESTS");
    assert_eq!(IGNORE_RULE, "/etc/udev/rules.d/71-cabbie-test-ignore.rules");
    assert_eq!(DEVICE_NAME_PREFIX, "cabbie-test");
    assert_eq!(SKIP_MARKER, "SKIPPED device test");
}

/// `enabled()` reads the real environment. The gate runs unit tests
/// without `CABBIE_DEVICE_TESTS=1`, so it must refuse there; with the
/// variable set it must follow the host's rule file.
#[test]
fn enabled_follows_the_real_environment() {
    let env_is_one = std::env::var_os(ENV_VAR).as_deref() == Some(OsStr::new("1"));
    assert_eq!(enabled(), env_is_one && Path::new(IGNORE_RULE).is_file());
}
