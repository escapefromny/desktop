//! The command line. The host runs the program with none; the installer
//! runs it with `--version` before changing anything. Debug logging is the
//! environment's (`EFNY_DOCK_DEBUG=1`), not an argument.
use std::ffi::OsString;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Talk to the host on stdin and stdout.
    Run,
    /// Print [`version`] and nothing else.
    Version,
}

/// What `--version` prints: the name and the package's version.
pub fn version() -> String {
    format!("efny-dock {}", env!("CARGO_PKG_VERSION"))
}

/// The arguments after the program's name, or what is wrong with them.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let args: Vec<OsString> = args.into_iter().collect();
    match args.as_slice() {
        [] => Ok(Command::Run),
        [one] if one == "--version" || one == "-V" => Ok(Command::Version),
        [one] => Err(format!(
            "unknown argument {:?}; the only one is --version",
            one.to_string_lossy()
        )),
        _ => Err(format!(
            "{} arguments given; the only one there is is --version, alone",
            args.len()
        )),
    }
}

/// Whether the environment turns debug logging on.
pub fn debug(value: Option<OsString>) -> bool {
    value.is_some_and(|v| v == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn no_arguments_run_and_version_prints_the_package_version() {
        assert_eq!(parse(os(&[])), Ok(Command::Run));
        assert_eq!(parse(os(&["--version"])), Ok(Command::Version));
        assert_eq!(parse(os(&["-V"])), Ok(Command::Version));
        assert_eq!(
            version(),
            format!("efny-dock {}", env!("CARGO_PKG_VERSION"))
        );
        assert!(version().starts_with("efny-dock 0."), "{}", version());
    }

    #[test]
    fn anything_else_is_an_error_that_names_it() {
        for bad in [
            &["--hosted"][..],
            &["--version", "x"],
            &["-v"],
            &["--Version"],
            &[""],
            &["--debug"],
            &["1920"],
        ] {
            let e = parse(os(bad)).unwrap_err();
            assert!(e.contains("--version"), "{bad:?}: {e}");
        }
        assert!(
            parse(os(&["--hosted"]))
                .unwrap_err()
                .contains("\"--hosted\"")
        );
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let e = parse([OsString::from_vec(vec![0xFF, b'x'])]).unwrap_err();
            assert!(e.contains("unknown argument"), "{e}");
        }
    }

    #[test]
    fn debug_only_for_one() {
        assert!(debug(Some("1".into())));
        for off in [None, Some("0"), Some(""), Some("yes"), Some("1 ")] {
            assert!(!debug(off.map(OsString::from)), "{off:?}");
        }
    }
}
