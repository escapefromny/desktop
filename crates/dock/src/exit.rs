//! The program's exit statuses (`PROTOCOL.md`, "Exit statuses").

/// stdin ended: the host is gone, or never said hello.
pub const OK: u8 = 0;
/// Something failed that the host can do nothing about: the dock window
/// could not open or was closed, stdin could not be read, the `hello`
/// could not be written, or the program hit a bug.
pub const FAILURE: u8 = 1;
/// The command line was wrong.
pub const USAGE: u8 = 2;
/// The host's first line was not a `hello` of this version.
pub const PROTOCOL: u8 = crate::protocol::EXIT_PROTOCOL as u8;
/// No Wayland display to show the dock on, or the one there was went away.
pub const NO_DISPLAY: u8 = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_status_is_distinct_and_protocol_is_the_protocols() {
        let all = [OK, FAILURE, USAGE, PROTOCOL, NO_DISPLAY];
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| a != b), "{a} twice");
        }
        assert_eq!(
            i64::from(PROTOCOL),
            i64::from(crate::protocol::EXIT_PROTOCOL)
        );
    }

    #[test]
    fn protocol_md_lists_exactly_these() {
        let doc = include_str!("../PROTOCOL.md");
        let section = doc
            .split("## Exit statuses")
            .nth(1)
            .expect("an Exit statuses section");
        let section = section.split("\n## ").next().unwrap_or_default();
        let listed: Vec<u8> = section
            .lines()
            .filter_map(|l| l.strip_prefix("| ")?.split(' ').next()?.parse().ok())
            .collect();
        assert_eq!(listed, [OK, FAILURE, USAGE, PROTOCOL, NO_DISPLAY]);
    }
}
