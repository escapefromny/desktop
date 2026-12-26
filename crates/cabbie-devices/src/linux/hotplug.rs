//! Watching `/dev/input` for devices that come and go (inotify, through
//! `notify`).
//!
//! A new node is reported when it is created and again whenever its
//! attributes change: udev creates the node first and sets its group and
//! mode a moment later, so the first open can fail with `EACCES`, and the
//! attribute change is the cue to try again. The daemon also retries on a
//! timer in case that cue is missed.
//!
//! udev adds a node's `/dev/input/by-id` links after that, and rules can
//! match on them, so a link that appears there is reported as its node
//! appearing again: the daemon reads the node's facts again and applies
//! the rules to what they say now.

use std::path::{Path, PathBuf};

use notify::event::{EventKind, ModifyKind};
use notify::{INotifyWatcher, RecursiveMode, Watcher};

use crate::daemon::{DeviceMsg, Notify};
use crate::linux::sysfs::{Roots, event_name};

/// What happened to a path.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cue {
    Created,
    /// Renamed into place (udev links by renaming a temporary link).
    Renamed,
    /// Its attributes changed (permissions, ownership).
    Changed,
    Removed,
}

/// The messages one filesystem event means. `read_link` resolves a
/// `by-id` link (`std::fs::read_link` outside tests).
pub fn messages(
    event: &notify::Event,
    read_link: &dyn Fn(&Path) -> Option<PathBuf>,
) -> Vec<DeviceMsg> {
    let cue = match event.kind {
        EventKind::Create(_) => Cue::Created,
        EventKind::Modify(ModifyKind::Name(_)) => Cue::Renamed,
        EventKind::Modify(ModifyKind::Metadata(_)) => Cue::Changed,
        EventKind::Remove(_) => Cue::Removed,
        _ => return Vec::new(),
    };
    let mut out: Vec<DeviceMsg> = Vec::new();
    for path in &event.paths {
        let msg = if is_by_id_link(path) {
            // A new link: its node appeared again. Removed links say
            // nothing; the node's own removal does.
            if !matches!(cue, Cue::Created | Cue::Renamed) {
                continue;
            }
            let target = read_link(path);
            let Some(e) = target.as_deref().and_then(event_name) else {
                continue;
            };
            DeviceMsg::Appeared {
                event: e.to_owned(),
            }
        } else {
            let Some(e) = event_name(path).filter(|_| cue != Cue::Renamed) else {
                continue;
            };
            let event = e.to_owned();
            if cue == Cue::Removed {
                DeviceMsg::Removed { event }
            } else {
                DeviceMsg::Appeared { event }
            }
        };
        if !out.contains(&msg) {
            out.push(msg);
        }
    }
    out
}

/// Whether `path` is an entry of a `by-id` directory.
fn is_by_id_link(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|d| d == "by-id")
}

/// Starts watching `<dev>/input` and its subdirectories (`by-id`, once
/// udev creates it). Events go to `notify` until the returned watcher is
/// dropped.
pub fn watch(roots: &Roots, notify: Notify) -> notify::Result<INotifyWatcher> {
    let mut watcher = INotifyWatcher::new(
        move |result: notify::Result<notify::Event>| match result {
            Ok(event) => {
                for msg in messages(&event, &|p| std::fs::read_link(p).ok()) {
                    notify(msg);
                }
            }
            Err(e) => log::warn!("watching /dev/input: {e}"),
        },
        notify::Config::default(),
    )?;
    watcher.watch(Path::new(&roots.input_dir()), RecursiveMode::Recursive)?;
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{CreateKind, MetadataKind, ModifyKind, RemoveKind, RenameMode};

    /// `messages`, with no link resolving.
    fn msgs(event: &notify::Event) -> Vec<DeviceMsg> {
        messages(event, &|_| None)
    }

    fn event(kind: EventKind, paths: &[&str]) -> notify::Event {
        paths
            .iter()
            .fold(notify::Event::new(kind), |e, p| e.add_path(p.into()))
    }

    #[test]
    fn creation_and_attribute_changes_are_appearances() {
        for kind in [
            EventKind::Create(CreateKind::File),
            EventKind::Create(CreateKind::Any),
            EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any)),
            EventKind::Modify(ModifyKind::Metadata(MetadataKind::Permissions)),
        ] {
            assert_eq!(
                msgs(&event(kind, &["/dev/input/event7"])),
                [DeviceMsg::Appeared {
                    event: "event7".into()
                }],
                "{kind:?}"
            );
        }
    }

    #[test]
    fn removal() {
        assert_eq!(
            msgs(&event(
                EventKind::Remove(RemoveKind::File),
                &["/dev/input/event7", "/dev/input/event8"]
            )),
            [
                DeviceMsg::Removed {
                    event: "event7".into()
                },
                DeviceMsg::Removed {
                    event: "event8".into()
                },
            ]
        );
    }

    #[test]
    fn other_nodes_and_events_are_ignored() {
        let create = EventKind::Create(CreateKind::File);
        assert_eq!(
            msgs(&event(create, &["/dev/input/mouse0", "/dev/input/by-id"])),
            []
        );
        for kind in [
            EventKind::Access(notify::event::AccessKind::Any),
            EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Any)),
            EventKind::Modify(ModifyKind::Name(RenameMode::Any)),
            EventKind::Other,
            EventKind::Any,
        ] {
            assert_eq!(msgs(&event(kind, &["/dev/input/event7"])), [], "{kind:?}");
        }
    }

    /// Resolves the links of a `by-id` directory as udev makes them.
    fn links(p: &Path) -> Option<PathBuf> {
        match p.to_str()? {
            "/dev/input/by-id/usb-Kbd-event-kbd" => Some("../event7".into()),
            "/dev/input/by-id/usb-Kbd-if01-event-mouse" => Some("../event8".into()),
            "/dev/input/by-id/usb-Kbd-mouse" => Some("../mouse2".into()),
            _ => None,
        }
    }

    #[test]
    fn a_new_by_id_link_is_its_node_appearing_again() {
        let kbd = "/dev/input/by-id/usb-Kbd-event-kbd";
        for kind in [
            EventKind::Create(CreateKind::Any),
            EventKind::Modify(ModifyKind::Name(RenameMode::To)),
            EventKind::Modify(ModifyKind::Name(RenameMode::Any)),
        ] {
            assert_eq!(
                messages(&event(kind, &[kbd]), &links),
                [DeviceMsg::Appeared {
                    event: "event7".into()
                }],
                "{kind:?}"
            );
        }
        // A rename reports the temporary name too; it no longer resolves.
        let both = event(
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
            &["/dev/input/by-id/.#usb-Kbd-event-kbd5f3a", kbd],
        );
        assert_eq!(
            messages(&both, &links),
            [DeviceMsg::Appeared {
                event: "event7".into()
            }]
        );
        // Two links to one node are one message.
        let two = event(
            EventKind::Create(CreateKind::Any),
            &[kbd, kbd, "/dev/input/by-id/usb-Kbd-if01-event-mouse"],
        );
        assert_eq!(
            messages(&two, &links),
            [
                DeviceMsg::Appeared {
                    event: "event7".into()
                },
                DeviceMsg::Appeared {
                    event: "event8".into()
                },
            ]
        );
    }

    #[test]
    fn other_by_id_changes_say_nothing() {
        let create = EventKind::Create(CreateKind::Any);
        // A link to a legacy mouse node, a dangling link, or another dir.
        for path in [
            "/dev/input/by-id/usb-Kbd-mouse",
            "/dev/input/by-id/gone",
            "/dev/input/by-path/usb-Kbd-event-kbd",
        ] {
            assert_eq!(messages(&event(create, &[path]), &links), [], "{path}");
        }
        // Removing a link, or changing its attributes, is not a cue.
        for kind in [
            EventKind::Remove(RemoveKind::Any),
            EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any)),
        ] {
            let e = event(kind, &["/dev/input/by-id/usb-Kbd-event-kbd"]);
            assert_eq!(messages(&e, &links), [], "{kind:?}");
        }
    }
}
