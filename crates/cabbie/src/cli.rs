//! Command-line parsing for the `cabbie` binary.
//!
//! Hand-rolled: the grammar is six subcommands and a handful of flags,
//! which does not justify an argument-parsing dependency.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

mod test_args;
#[cfg(test)]
mod tests;

pub use test_args::TestArgs;
use test_args::parse_test;

/// Usage text printed for `--help` and after a usage error.
pub const USAGE: &str = "\
Usage: cabbie <command> [args]

Commands:
  serve                 Run the daemon
  devices               List input devices and how each was classified
  check [path]          Validate the config tree, or one file
  test --app <class> [--title <t>] [--kbtype <k>] [options] <combo>...
                        Print what each combo would fire, and which keymap
                        supplied it (see docs/cabbie-test.md)
  context               Print the live context from the running daemon
  doctor [--non-interactive]
                        Check the installation; --non-interactive skips the
                        IBus typing test

Test options:
  --app-id <id>         The window's app_id (default: the --app class)
  --kbtype <k>          apple, windows, ibm, chromebook or pc (default: apple)
  --device <name>       The keyboard's name, as `when.device` sees it
  --desktop <name>, --distro <id>, --desktop-version <major>
                        The environment `when` tests (default: none)
  --setting <name=value>, --feature <name=on|off>, --state <name=value>
                        Runtime values; each may be given more than once
  --numlock <on|off>, --capslock <on|off>
                        The LED state (default: off)
  --taps <n>            Tap each combo's key n times, for multitap
  A combo is in Mac terms (Shift-Cmd-N), or physical keys (keys:CAPSLOCK+C)

Options:
  -h, --help            Print this help
  -V, --version         Print the version";

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Serve,
    Devices,
    Check {
        path: Option<PathBuf>,
    },
    Test(Box<TestArgs>),
    Context,
    /// `cabbie doctor`; `non_interactive` skips the IBus typing test.
    Doctor {
        non_interactive: bool,
    },
    Help,
    Version,
}

impl Command {
    /// The subcommand's name as typed on the command line.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Serve => "serve",
            Self::Devices => "devices",
            Self::Check { .. } => "check",
            Self::Test(_) => "test",
            Self::Context => "context",
            Self::Doctor { .. } => "doctor",
            Self::Help => "help",
            Self::Version => "version",
        }
    }
}

/// Why a command line was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    MissingCommand,
    UnknownCommand(String),
    UnexpectedArgument {
        command: &'static str,
        arg: String,
    },
    MissingValue {
        flag: &'static str,
    },
    DuplicateFlag {
        flag: &'static str,
    },
    MissingRequired {
        command: &'static str,
        what: &'static str,
    },
    NotUnicode(OsString),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCommand => write!(f, "no command given"),
            Self::UnknownCommand(c) => write!(f, "unknown command `{c}`"),
            Self::UnexpectedArgument { command, arg } => {
                write!(f, "unexpected argument `{arg}` for `{command}`")
            }
            Self::MissingValue { flag } => write!(f, "`{flag}` needs a value"),
            Self::DuplicateFlag { flag } => write!(f, "`{flag}` given more than once"),
            Self::MissingRequired { command, what } => {
                write!(f, "`{command}` needs {what}")
            }
            Self::NotUnicode(arg) => write!(f, "argument {arg:?} is not valid UTF-8"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parses the arguments that follow the program name.
pub fn parse<I>(args: I) -> Result<Command, ParseError>
where
    I: IntoIterator<Item = OsString>,
{
    let mut args = args.into_iter();
    let Some(first) = args.next() else {
        return Err(ParseError::MissingCommand);
    };
    let first = into_string(first)?;
    let command = match first.as_str() {
        "-h" | "--help" => return Ok(Command::Help),
        "-V" | "--version" => return Ok(Command::Version),
        "serve" => Command::Serve,
        "devices" => Command::Devices,
        "context" => Command::Context,
        "check" => return parse_check(args),
        "doctor" => return parse_doctor(args),
        "test" => return parse_test(args),
        _ => return Err(ParseError::UnknownCommand(first)),
    };
    match args.next() {
        None => Ok(command),
        Some(arg) => {
            let arg = into_string(arg)?;
            if is_help(&arg) {
                Ok(Command::Help)
            } else {
                Err(unexpected(command.name(), &arg))
            }
        }
    }
}

fn parse_check(args: impl Iterator<Item = OsString>) -> Result<Command, ParseError> {
    let mut path = None;
    for arg in args {
        let Some(text) = arg.to_str() else {
            // Paths need not be UTF-8.
            if path.is_some() {
                return Err(unexpected("check", &arg.to_string_lossy()));
            }
            path = Some(PathBuf::from(arg));
            continue;
        };
        if is_help(text) {
            return Ok(Command::Help);
        }
        if text.starts_with('-') || path.is_some() {
            return Err(unexpected("check", text));
        }
        path = Some(PathBuf::from(arg));
    }
    Ok(Command::Check { path })
}

fn parse_doctor(args: impl Iterator<Item = OsString>) -> Result<Command, ParseError> {
    let mut non_interactive = false;
    for arg in args {
        let arg = into_string(arg)?;
        match arg.as_str() {
            a if is_help(a) => return Ok(Command::Help),
            "--non-interactive" if non_interactive => {
                return Err(ParseError::DuplicateFlag {
                    flag: "--non-interactive",
                });
            }
            "--non-interactive" => non_interactive = true,
            a => return Err(unexpected("doctor", a)),
        }
    }
    Ok(Command::Doctor { non_interactive })
}

pub(crate) fn is_help(arg: &str) -> bool {
    matches!(arg, "-h" | "--help")
}

pub(crate) fn unexpected(command: &'static str, arg: &str) -> ParseError {
    ParseError::UnexpectedArgument {
        command,
        arg: arg.to_owned(),
    }
}

pub(crate) fn into_string(arg: OsString) -> Result<String, ParseError> {
    arg.into_string().map_err(ParseError::NotUnicode)
}
