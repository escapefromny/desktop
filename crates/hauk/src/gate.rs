//! Whether to start at all. Pure but for the files it is given.
//!
//! Hauk is in the compositor, and what goes wrong in it ends the session.
//! So it can be turned off without one (`EFNY_HAUK=0`, or the file
//! `hauk.disabled`), and it sits the next login out by itself after one that
//! crashed just as it had started.
#![deny(unsafe_code)]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// How long it has to go well.
pub(crate) const TRIAL_SECONDS: u32 = 30;

#[derive(Debug, PartialEq)]
pub(crate) enum Decision {
    /// Remove this file after `TRIAL_SECONDS`, or when the session ends in
    /// order.
    Start(Option<PathBuf>),
    TurnedOff,
    SitOut,
}

/// `$<variable>/escapefromny`, or `<home>/<fallback>/escapefromny`.
fn ours(
    env: &impl Fn(&str) -> Option<OsString>,
    variable: &str,
    fallback: &str,
) -> Option<PathBuf> {
    let absolute = |v: OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
    env(variable)
        .and_then(absolute)
        .or_else(|| Some(env("HOME").and_then(absolute)?.join(fallback)))
        .map(|p| p.join("escapefromny"))
}

pub(crate) fn decide(env: impl Fn(&str) -> Option<OsString>) -> Decision {
    let disabled = ours(&env, "XDG_CONFIG_HOME", ".config").map(|p| p.join("hauk.disabled"));
    if env("EFNY_HAUK").is_some_and(|v| v == "0") || disabled.is_some_and(|p| p.exists()) {
        return Decision::TurnedOff;
    }
    let Some(starting) = ours(&env, "XDG_CACHE_HOME", ".cache").map(|p| p.join("hauk.starting"))
    else {
        return Decision::Start(None);
    };
    if fs::remove_file(&starting).is_ok() {
        return Decision::SitOut;
    }
    Decision::Start(mark(&starting).then_some(starting))
}

fn mark(file: &Path) -> bool {
    file.parent()
        .is_some_and(|dir| fs::create_dir_all(dir).is_ok())
        && fs::write(file, "").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home of the test's own.
    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Home {
            let dir = std::env::temp_dir().join(format!("hauk-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Home(dir)
        }

        fn decide(&self) -> Decision {
            decide(|k| (k == "HOME").then(|| self.0.clone().into()))
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn sits_out_the_login_after_one_that_crashed_at_once() {
        let home = Home::new("trial");
        let Decision::Start(Some(starting)) = home.decide() else {
            panic!("the first")
        };
        assert!(starting.exists());
        // The session crashed before it was removed.
        assert_eq!(home.decide(), Decision::SitOut);
        let Decision::Start(Some(starting)) = home.decide() else {
            panic!("then it tries again")
        };
        fs::remove_file(starting).unwrap();
        assert!(
            matches!(home.decide(), Decision::Start(Some(_))),
            "after one that went well"
        );
    }

    #[test]
    fn can_be_turned_off() {
        let home = Home::new("off");
        let config = home.0.join(".config/escapefromny");
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("hauk.disabled"), "").unwrap();
        assert_eq!(home.decide(), Decision::TurnedOff);
        assert_eq!(
            decide(|k| (k == "EFNY_HAUK").then(|| "0".into())),
            Decision::TurnedOff
        );
    }

    #[test]
    fn starts_without_a_place_for_its_mark() {
        assert_eq!(decide(|_| None), Decision::Start(None));
        assert_eq!(
            decide(|k| (k == "HOME").then(|| "/dev/null".into())),
            Decision::Start(None)
        );
    }
}
