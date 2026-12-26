//! `/etc/modules-load.d/uinput.conf`: the uinput module loads at boot.

use std::path::Path;

use super::overlaid;
use crate::doctor::INSTALL;
use crate::doctor::report::Finding;
use crate::doctor::system::System;

const NAME: &str = "uinput module";

/// The file the spec names.
pub const CONF: &str = "/etc/modules-load.d/uinput.conf";

/// modules-load.d(5) directories, highest priority first.
const DIRS: [&str; 4] = [
    "/etc/modules-load.d",
    "/run/modules-load.d",
    "/usr/local/lib/modules-load.d",
    "/usr/lib/modules-load.d",
];

/// Whether a modules-load.d file lists `uinput`: one module per line, `#`
/// and `;` start comments.
pub fn lists_uinput(text: &str) -> bool {
    text.lines().map(str::trim).any(|l| l == "uinput")
}

pub fn check(sys: &dyn System) -> Finding {
    let source = overlaid(sys, &DIRS, ".conf").into_iter().find(|path| {
        sys.read_file(Path::new(path))
            .is_ok_and(|text| lists_uinput(&text))
    });
    let Some(source) = source else {
        return Finding::fail(
            NAME,
            "no modules-load.d file loads uinput at boot",
            format!("{INSTALL} (installs {CONF})"),
        );
    };
    let note = if source == CONF {
        String::new()
    } else {
        format!(" (the install uses {CONF})")
    };
    if sys.stat(Path::new("/dev/uinput")).is_err() {
        return Finding::warn(
            NAME,
            format!("{source} loads uinput at boot{note}, but /dev/uinput does not exist now"),
            "`sudo modprobe uinput`, or reboot",
        );
    }
    Finding::pass(NAME, format!("{source} loads uinput at boot{note}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::fake::Fake;
    use crate::doctor::report::Status;

    const SHIPPED: &str = include_str!("../../../../../install/uinput.conf");

    fn loaded(sys: Fake) -> Fake {
        sys.stat("/dev/uinput", 0, 994, 0o660)
    }

    #[test]
    fn the_shipped_file_lists_uinput_and_passes() {
        assert!(lists_uinput(SHIPPED));
        let modules: Vec<_> = SHIPPED
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with(['#', ';']))
            .collect();
        assert_eq!(modules, ["uinput"]);
        let f = check(&loaded(Fake::new().file(CONF, SHIPPED)));
        assert_eq!(f.status, Status::Pass, "{f:?}");
        assert_eq!(f.reason, format!("{CONF} loads uinput at boot"));
    }

    #[test]
    fn parsing_ignores_comments_and_other_modules() {
        assert!(lists_uinput("# x\n  uinput  \n"));
        assert!(!lists_uinput("# uinput\n; uinput\nuinputx\nevdev\n"));
        assert!(!lists_uinput(""));
    }

    #[test]
    fn another_file_passes_and_says_so() {
        let sys = loaded(Fake::new().file("/usr/lib/modules-load.d/x.conf", "uinput\n"));
        let f = check(&sys);
        assert_eq!(f.status, Status::Pass);
        assert!(
            f.reason
                .contains("(the install uses /etc/modules-load.d/uinput.conf)")
        );
    }

    #[test]
    fn a_masked_file_does_not_count() {
        let sys = loaded(
            Fake::new()
                .file("/etc/modules-load.d/x.conf", "")
                .file("/usr/lib/modules-load.d/x.conf", "uinput\n")
                .file("/etc/modules-load.d/uinput.txt", "uinput\n"),
        );
        assert_eq!(check(&sys).status, Status::Fail);
    }

    #[test]
    fn fails_when_nothing_loads_it() {
        let f = check(&loaded(Fake::new().file(CONF, "# uinput\n")));
        assert_eq!(f.status, Status::Fail);
        assert!(f.fix.unwrap().contains(CONF));
    }

    #[test]
    fn warns_when_not_loaded_now() {
        let f = check(&Fake::new().file(CONF, SHIPPED));
        assert_eq!(f.status, Status::Warn);
        assert!(f.fix.unwrap().contains("modprobe uinput"));
    }
}
