//! Keeps the memory small. glibc gives threads pools of their own to take
//! memory from, up to eight for every core, and each takes 2 MB at once. The
//! bar has many threads that do next to nothing, and that came to 300 MB.
//! It reads how many there may be only as a program starts, so the bar
//! starts itself again with the answer.
use std::ffi::OsStr;
use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::log;

/// Not for the programs the bar starts, which have use for more.
pub const POOLS: &str = "MALLOC_ARENA_MAX";
/// Enough that two busy threads do not wait for each other.
const FEW: &str = "2";

/// How to start again, or None if someone has said how many there may be.
fn again(program: &OsStr, args: impl Iterator<Item = std::ffi::OsString>, said: Option<&OsStr>) -> Option<Command> {
    if said.is_some() {
        return None;
    }
    let mut command = Command::new(program);
    command.args(args).env(POOLS, FEW);
    Some(command)
}

/// Call it first of all, before there are threads. It is the same process
/// after, with the same files open; if it cannot be, the bar goes on as it is.
pub fn start() {
    let Ok(program) = std::env::current_exe() else { return };
    if let Some(mut command) = again(program.as_os_str(), std::env::args_os().skip(1), std::env::var_os(POOLS).as_deref()) {
        let e = command.exec();
        log::line(format_args!("cannot start again with less memory: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_again_once_with_the_same_arguments() {
        let args = || ["--hosted".into()].into_iter();
        let command = again(OsStr::new("/bar"), args(), None).unwrap();
        assert_eq!(command.get_program(), "/bar");
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["--hosted"]);
        assert_eq!(command.get_envs().collect::<Vec<_>>(), [(OsStr::new(POOLS), Some(OsStr::new(FEW)))]);
        assert!(again(OsStr::new("/bar"), args(), Some(OsStr::new(FEW))).is_none(), "or it would go on for ever");
    }
}
