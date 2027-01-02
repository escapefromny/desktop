//! The desktop's interface font, and when it changes.

use std::process::Command;

use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::OwnedValue;

const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_SETTINGS: &str = "org.freedesktop.portal.Settings";
const INTERFACE_NS: &str = "org.gnome.desktop.interface";

/// Resolves the system interface font family via `gsettings` + `fc-match`.
pub fn read() -> String {
    let raw = run_output("gsettings", &["get", INTERFACE_NS, "font-name"]);
    let base = parse_family(&raw);
    let resolved = if base.is_empty() {
        String::new()
    } else {
        run_output("fc-match", &["-f", "%{family[0]}", base])
    };
    if resolved.is_empty() {
        "sans-serif".to_owned()
    } else {
        resolved
    }
}

/// Watches the desktop portal's `SettingChanged` signal on a background
/// thread and sends the font family whenever it is another.
///
/// The thread ends with the first change after the receiver is dropped.
pub fn watch() -> async_channel::Receiver<String> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || {
        let Ok(heard) = changes() else {
            return;
        };
        let mut last = read();
        for message in heard {
            let Ok(message) = message else {
                return;
            };
            let body = message.body();
            let Ok((ns, key, _)) = body.deserialize::<(String, String, OwnedValue)>() else {
                continue;
            };
            if ns != INTERFACE_NS || key != "font-name" {
                continue;
            }
            let next = read();
            if next != last {
                last.clone_from(&next);
                if tx.send_blocking(next).is_err() {
                    return;
                }
            }
        }
    });
    rx
}

fn changes() -> zbus::Result<MessageIterator> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(PORTAL_SETTINGS)?
        .member("SettingChanged")?
        .path(PORTAL_PATH)?
        .build();
    MessageIterator::for_match_rule(rule, &Connection::session()?, None)
}

fn parse_family(setting: &str) -> &str {
    setting
        .trim()
        .trim_matches('\'')
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')
        .trim_end()
}

fn run_output(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_family_out_of_the_setting() {
        assert_eq!(parse_family("'Adwaita Sans 11'"), "Adwaita Sans");
        assert_eq!(parse_family("'Ubuntu Sans 10.5'"), "Ubuntu Sans");
        assert_eq!(parse_family(""), "");
    }
}
