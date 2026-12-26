//! Group and user lookups from `/etc/group`, `/etc/passwd` and
//! `/proc/self/status`, and the `input` group check: cabbie needs to read
//! the keyboards and write `/dev/uinput`, which `input` membership gives,
//! and so does logind's uaccess ACL (the udev rule tags both) for the user
//! at the seat. When the session already has that access the group does
//! not matter; otherwise membership is only a warning, since the access
//! may come from the seat the check did not run at.

use std::path::Path;

use crate::doctor::INSTALL;
use crate::doctor::report::Finding;
use crate::doctor::system::System;

pub const INPUT_GROUP: &str = "input";
const NAME: &str = "input group";

/// Where udev links each keyboard's event node (`*-event-kbd`).
pub const KEYBOARD_LINKS: [&str; 2] = ["/dev/input/by-path", "/dev/input/by-id"];
/// The device cabbie creates its virtual keyboard through.
pub const UINPUT: &str = "/dev/uinput";

/// Whether this session can already do what cabbie needs: read every
/// keyboard and write `/dev/uinput`. `None` when there is no keyboard
/// link to judge by.
pub fn has_access(sys: &dyn System) -> Option<bool> {
    let keyboards: Vec<String> = KEYBOARD_LINKS
        .iter()
        .flat_map(|dir| {
            let names = sys.list_dir(Path::new(dir)).unwrap_or_default();
            names
                .into_iter()
                .filter(|n| n.ends_with("-event-kbd"))
                .map(move |n| format!("{dir}/{n}"))
        })
        .collect();
    if keyboards.is_empty() {
        return None;
    }
    Some(
        sys.access(Path::new(UINPUT), true)
            && keyboards.iter().all(|k| sys.access(Path::new(k), false)),
    )
}

const ACCESS: &str = "this session can read the keyboards and write /dev/uinput (logind's uaccess)";

/// One `/etc/group` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub gid: u32,
    pub members: Vec<String>,
}

/// Parses group(5) lines (`name:password:gid:member,member`), skipping
/// malformed ones.
pub fn parse_groups(text: &str) -> Vec<Group> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split(':');
            let name = f.next()?;
            let gid = f.nth(1)?.parse().ok()?;
            let members = f.next()?;
            (!name.is_empty()).then(|| Group {
                name: name.to_owned(),
                gid,
                members: members
                    .split(',')
                    .filter(|m| !m.is_empty())
                    .map(str::to_owned)
                    .collect(),
            })
        })
        .collect()
}

/// The gid of the `input` group, if `/etc/group` has one.
pub fn input_gid(sys: &dyn System) -> Option<u32> {
    let text = sys.read_file(Path::new("/etc/group")).ok()?;
    parse_groups(&text)
        .into_iter()
        .find(|g| g.name == INPUT_GROUP)
        .map(|g| g.gid)
}

/// The doctor process's identity from `/proc/self/status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Me {
    pub uid: u32,
    pub gid: u32,
    /// Supplementary groups of this process (and so of this session).
    pub groups: Vec<u32>,
}

/// Parses the `Uid:`, `Gid:` and `Groups:` lines of proc_pid_status(5).
pub fn parse_status(text: &str) -> Option<Me> {
    let field = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key))
            .map(|rest| rest.split_whitespace().filter_map(|n| n.parse().ok()))
    };
    Some(Me {
        uid: field("Uid:")?.next()?,
        gid: field("Gid:")?.next()?,
        groups: field("Groups:").map(Iterator::collect).unwrap_or_default(),
    })
}

/// The user name for `uid` from passwd(5) lines.
pub fn user_name(passwd: &str, uid: u32) -> Option<String> {
    passwd.lines().find_map(|line| {
        let mut f = line.split(':');
        let name = f.next()?;
        (f.nth(1)?.parse() == Ok(uid)).then(|| name.to_owned())
    })
}

/// The user is in the `input` group, in the group database and in this
/// session.
pub fn check(sys: &dyn System) -> Finding {
    let Ok(groups) = sys.read_file(Path::new("/etc/group")) else {
        return Finding::warn(
            NAME,
            "cannot read /etc/group",
            "check /etc/group is readable",
        );
    };
    let Some(input) = parse_groups(&groups)
        .into_iter()
        .find(|g| g.name == INPUT_GROUP)
    else {
        if has_access(sys) == Some(true) {
            return Finding::pass(NAME, format!("there is no `input` group, but {ACCESS}"));
        }
        return Finding::fail(
            NAME,
            "there is no `input` group in /etc/group",
            format!("create it with `sudo groupadd --system input`, then re-run {INSTALL}"),
        );
    };
    let me = sys
        .read_file(Path::new("/proc/self/status"))
        .ok()
        .and_then(|s| parse_status(&s));
    let Some(me) = me else {
        return Finding::warn(
            NAME,
            "cannot read /proc/self/status",
            "check /proc is mounted",
        );
    };
    let name = sys
        .read_file(Path::new("/etc/passwd"))
        .ok()
        .and_then(|p| user_name(&p, me.uid));
    let who = name.clone().unwrap_or_else(|| format!("uid {}", me.uid));
    let in_session = me.gid == input.gid || me.groups.contains(&input.gid);
    let in_db = name.as_ref().is_some_and(|n| input.members.contains(n));
    if in_session {
        return Finding::pass(NAME, format!("{who} is in `input` (gid {})", input.gid));
    }
    if has_access(sys) == Some(true) {
        return Finding::pass(NAME, format!("{who} is not in `input`, but {ACCESS}"));
    }
    if in_db {
        return Finding::warn(
            NAME,
            format!("{who} was added to `input`, but this session started before that"),
            "log out and back in",
        );
    }
    Finding::warn(
        NAME,
        format!("{who} is not in the `input` group"),
        format!(
            "`sudo usermod -aG input {}`, then log out and back in",
            name.as_deref().unwrap_or("$USER")
        ),
    )
}

#[cfg(test)]
mod access_tests;
#[cfg(test)]
mod tests;
