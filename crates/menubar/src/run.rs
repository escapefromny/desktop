//! Runs what the bar runs itself: links, a curated menu's commands and the
//! skull's items.
use std::process::{Command, Stdio};

use efnyui::thrift::POOLS;

use crate::log;
use crate::rows::Act;
use crate::system;

/// The program and arguments for `act`; None if there is no command for it.
pub fn command(act: &Act) -> Option<Vec<&str>> {
    match act {
        // Done by whoever answers the bar.
        Act::Daemon { .. } | Act::PowerMode(_) | Act::Sound(_) | Act::Wifi(_) | Act::Bluetooth(_) | Act::Window(_) | Act::Keys(_) | Act::AskPassword { .. } => None,
        Act::Url(url) => Some(vec!["xdg-open", url]),
        Act::Exec(line) => Some(vec!["sh", "-c", line]),
        Act::System(item) => Some(system::command(*item)),
    }
}

/// Starts it and lets it go.
pub fn start(command: &[&str]) {
    let [program, args @ ..] = command else { return };
    // Nothing of ours to read or write: stdin and stdout will be the host's.
    match Command::new(program).args(args).env_remove(POOLS).stdin(Stdio::null()).stdout(Stdio::null()).spawn() {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => log::line(format_args!("starting {program} failed: {e}")),
    }
}

/// What a program prints, trimmed; empty if it fails.
pub fn output(command: &[&str]) -> String {
    let [program, args @ ..] = command else { return String::new() };
    let out = Command::new(program).args(args).env_remove(POOLS).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_runs_where() {
        let daemon = Act::Daemon { menu: "m".into(), id: "i".into(), action: "a".into() };
        assert_eq!(command(&daemon), None);
        assert_eq!(command(&Act::Url("https://x/?a=b c".into())).unwrap(), ["xdg-open", "https://x/?a=b c"]);
        assert_eq!(command(&Act::Exec("a | b".into())).unwrap(), ["sh", "-c", "a | b"]);
        assert_eq!(command(&Act::System(system::Item::Sleep)).unwrap(), ["systemctl", "suspend"]);
    }

    #[test]
    fn a_program_that_is_not_there_is_no_harm() {
        start(&["/no/such/program"]);
        start(&[]);
        assert_eq!(output(&["/no/such/program"]), "");
        assert_eq!(output(&["echo", "hi"]), "hi");
    }
}
