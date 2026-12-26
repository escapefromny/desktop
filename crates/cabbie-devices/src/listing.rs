//! `cabbie devices`: every input device, how it is classified and why.
//!
//! Reads sysfs only: listing devices never opens an event node, needs no
//! permission on `/dev/input`, and grabs nothing.

use std::fmt;
use std::io;

use cabbie_config::{Config, Settings};

use crate::classify::{Classified, Handling, classify, keypad_excluded};
use crate::facts::DeviceFacts;
use crate::kbtype::{self, Step};
use crate::linux::sysfs::{self, Roots};
use crate::mode::Mode;
use crate::rules::synthetic_id_with_phys;

/// One listed device.
#[derive(Clone, Debug)]
pub struct Listed {
    pub event: String,
    pub facts: DeviceFacts,
    pub classified: Classified,
    pub kbtype: Option<(cabbie_config::KbType, Step)>,
    pub keypad_excluded: bool,
}

/// A device whose sysfs attributes could not be read.
#[derive(Debug)]
pub struct Unreadable {
    pub event: String,
    pub error: io::Error,
}

/// Classifies every event node under `roots`, as `serve` would with
/// `config`'s device rules and `settings` (the config's, with the runtime
/// settings layered over them, as `serve` has them) in `mode`.
pub fn list(
    roots: &Roots,
    config: &Config,
    settings: &Settings,
    mode: &Mode,
) -> io::Result<(Vec<Listed>, Vec<Unreadable>)> {
    let rules = config.devices();
    let mut listed = Vec::new();
    let mut unreadable = Vec::new();
    for event in sysfs::event_nodes(roots)? {
        match sysfs::read_facts(roots, &event) {
            Ok(facts) => {
                let classified = classify(&facts, rules, mode);
                let kbtype = matches!(classified.handling, Handling::Grab { .. })
                    .then(|| kbtype::resolve(&facts, rules, settings));
                listed.push(Listed {
                    keypad_excluded: keypad_excluded(&facts, rules),
                    event,
                    facts,
                    classified,
                    kbtype,
                });
            }
            Err(error) => unreadable.push(Unreadable { event, error }),
        }
    }
    Ok((listed, unreadable))
}

impl fmt::Display for Listed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.classified.handling {
            Handling::Grab {
                forward_pointer: true,
            } => "grabbed, pointer events forwarded",
            Handling::Grab { .. } => "grabbed",
            Handling::Watch => "watched",
            Handling::Leave => "left alone",
        };
        writeln!(f, "{}: {:?}", self.facts.node, self.facts.name)?;
        writeln!(f, "  class: {} ({what})", self.classified.class.name())?;
        if let Some((kb, step)) = &self.kbtype {
            writeln!(f, "  type: {} ({step})", kb.name())?;
        }
        if self.keypad_excluded {
            writeln!(f, "  keypad: excluded from the numpad modmaps")?;
        }
        writeln!(f, "  id: {}", synthetic_id_with_phys(&self.facts))?;
        for link in &self.facts.by_id {
            writeln!(f, "  path: {link}")?;
        }
        if !self.facts.uniq.is_empty() {
            writeln!(f, "  uniq: {}", self.facts.uniq)?;
        }
        writeln!(f, "  reason: {}", self.classified.reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::linux::fake_tree::FakeTree;
    use crate::rules::name_hash;

    #[test]
    fn lists_and_explains_every_device() {
        let tree = FakeTree::new("listing");
        tree.add("event2", &fixtures::power_button());
        tree.add("event4", &fixtures::magic_keyboard());
        tree.add("event9", &fixtures::combo_receiver());
        tree.add("event20", &fixtures::rustdesk());
        tree.add("event5", &fixtures::mouse());
        let config =
            fixtures::config("[devices]\nkeypad_exclude = [\"Wireless Combo Receiver\"]\n");
        let (listed, unreadable) =
            list(&tree.roots(), &config, config.settings(), &Mode::Normal).unwrap();
        assert!(unreadable.is_empty());
        let text: String = listed.iter().map(|l| format!("{l}\n")).collect();
        let hash = |n: &str| format!("{:08x}", name_hash(n));
        let want = format!(
            "/dev/input/event2: \"Power Button\"
  class: ignored (left alone)
  id: b0019:v0000:p0000:e0000:n{}@LNXPWRBN/button/input0
  reason: no letter keys with KEY_ENTER, and no pointer axes

/dev/input/event4: \"Apple Inc. Magic Keyboard\"
  class: keyboard (grabbed)
  type: apple (name pattern \"magic … keyboard\")
  id: b0003:v05ac:p029c:e0111:n{}@usb-0000:00:14.0-1/input0
  path: /dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd
  uniq: F0B3EC0AA1B2
  reason: reports EV_KEY with letter keys and KEY_ENTER

/dev/input/event5: \"Logitech USB Optical Mouse\"
  class: pointer (watched)
  id: b0003:v046d:pc077:e0111:n{}@usb-0000:00:14.0-3/input0
  reason: reports EV_REL or touch axes; watched, never grabbed

/dev/input/event9: \"Wireless Combo Receiver\"
  class: keyboard (grabbed, pointer events forwarded)
  type: apple (PC keyboard, by pc_layout)
  keypad: excluded from the numpad modmaps
  id: b0003:v1997:p2433:e0110:n{}@usb-0000:00:14.0-2/input0
  reason: keyboard that also reports EV_REL; its pointer events are forwarded on cabbie's pointer

/dev/input/event20: \"RustDesk UInput Keyboard\"
  class: virtual (left alone)
  id: b0003:v0000:p0000:e0000:n{}
  reason: virtual device (uinput: sysfs path under /devices/virtual/input/); grabbed only if an include rule names it

",
            hash("Power Button"),
            hash("Apple Inc. Magic Keyboard"),
            hash("Logitech USB Optical Mouse"),
            hash("Wireless Combo Receiver"),
            hash("RustDesk UInput Keyboard"),
        );
        assert_eq!(text, want);
    }

    #[test]
    fn unreadable_devices_are_reported_not_fatal() {
        let tree = FakeTree::new("listing-bad");
        tree.add("event5", &fixtures::mouse());
        tree.add("event6", &fixtures::mouse_at("event6"));
        tree.remove("event6", "name");
        let config = fixtures::config("");
        let (listed, unreadable) =
            list(&tree.roots(), &config, config.settings(), &Mode::Normal).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(unreadable.len(), 1);
        assert_eq!(unreadable[0].event, "event6");
    }

    #[test]
    fn a_missing_input_directory_is_an_error() {
        let tree = FakeTree::new("listing-none");
        std::fs::remove_dir_all(tree.root.join("dev/input")).unwrap();
        let config = fixtures::config("");
        assert!(list(&tree.roots(), &config, config.settings(), &Mode::Normal).is_err());
    }

    #[test]
    fn keyboard_types_follow_the_settings_given_not_the_configs() {
        let tree = FakeTree::new("listing-settings");
        tree.add("event9", &fixtures::combo_receiver());
        tree.add("event4", &fixtures::magic_keyboard());
        let config = fixtures::config("");
        let position = fixtures::settings("[settings]\npc_layout = \"position\"\n");
        let (listed, _) = list(&tree.roots(), &config, &position, &Mode::Normal).unwrap();
        let types: Vec<String> = listed
            .iter()
            .map(|l| l.kbtype.as_ref().unwrap().0.name().to_owned())
            .collect();
        assert_eq!(types, ["apple", "windows"]);
    }
}
