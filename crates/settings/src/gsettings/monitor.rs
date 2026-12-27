//! Live `gsettings monitor` child process handle with deterministic cleanup on drop.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command};
use std::thread::JoinHandle;

use anyhow::{Context, Result};

/// Active `gsettings monitor` handle. Kills and reaps the child process on drop.
#[derive(Debug)]
pub struct Monitor {
    rx: async_channel::Receiver<String>,
    child: Option<Child>,
    thread: Option<JoinHandle<()>>,
}

impl Monitor {
    pub(super) fn spawn(mut cmd: Command) -> Result<Self> {
        let mut child = cmd.spawn().context("failed to spawn gsettings monitor")?;
        let stdout = child
            .stdout
            .take()
            .context("gsettings monitor stdout was not piped")?;
        let (tx, rx) = async_channel::unbounded();
        let thread = std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if let Some(key) = parse_monitor_line(&line)
                            && tx.send_blocking(key.to_owned()).is_err()
                        {
                            break;
                        }
                    }
                }
            }
        });
        Ok(Self {
            rx,
            child: Some(child),
            thread: Some(thread),
        })
    }

    /// Receiver yielding the GSettings key name on each external change.
    pub fn receiver(&self) -> &async_channel::Receiver<String> {
        &self.rx
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn parse_monitor_line(line: &str) -> Option<&str> {
    let key = line.split(':').next()?.trim();
    (!key.is_empty()).then_some(key)
}

#[cfg(test)]
mod tests {
    use std::process::Stdio;

    use super::*;

    #[test]
    fn parses_monitor_output_lines() {
        assert_eq!(
            parse_monitor_line("menubar-opacity: 75\n"),
            Some("menubar-opacity")
        );
        assert_eq!(
            parse_monitor_line("dock-stacks: [{'path': 'xdg:download'}]\n"),
            Some("dock-stacks")
        );
        assert_eq!(parse_monitor_line("   \n"), None);
    }

    #[test]
    fn monitor_kills_and_reaps_child_on_drop() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "printf 'menubar-opacity: 80\\n'; exec sleep 60"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let monitor = Monitor::spawn(cmd).unwrap();
        let key = monitor.receiver().recv_blocking().unwrap();
        assert_eq!(key, "menubar-opacity");
        drop(monitor);
    }
}
