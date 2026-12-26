//! The session over a private bus, a fake notification daemon and the
//! real daemon on fake I/O.

mod support;

mod context;
mod display_chords;
mod effects;
mod environment;
mod errors;
mod generation;
mod ibus;
mod kvm;
mod lifecycle;
mod methods;
mod no_key_data;
mod notify;
mod reload;
mod startup;

use cabbie_config::Key;

use support::*;

/// A key's code.
fn code(name: &str) -> u16 {
    Key::from_name(name).unwrap().code()
}

/// The keyboard every rig types on, as `event4`.
fn kbd() -> Vec<(String, cabbie_devices::facts::DeviceFacts)> {
    vec![keyboard(4, "test kbd")]
}

/// One keymap file, `name`, with `when` and one `map` row.
fn keymap(name: &str, when: &str, row: &str) -> (String, String) {
    (
        format!("keymaps/{name}.toml"),
        format!("[[keymap]]\nname = \"{name}\"\nwhen = {when}\n[keymap.map]\n{row}\n"),
    )
}

const GROUPS: (&str, &str) = ("groups.toml", "[app]\nterminals = [\"kitty\"]\n");

fn groups() -> (String, String) {
    (GROUPS.0.to_owned(), GROUPS.1.to_owned())
}

impl Rig {
    /// Taps `key` with Cmd (Left Meta on an Apple-typed keyboard) held,
    /// and returns the keys written, once the daemon has handled them.
    /// Cmd plus `key`, pressed and released, without waiting.
    fn press_cmd(&self, key: &str) {
        let dev = self.id("event4");
        self.key(dev, code("LEFTMETA"), 1);
        self.key(dev, code(key), 1);
        self.key(dev, code(key), 0);
        self.key(dev, code("LEFTMETA"), 0);
    }

    /// [`Rig::press_cmd`], then the keys that went out.
    fn cmd(&mut self, key: &str) -> Vec<(u16, i32)> {
        self.press_cmd(key);
        self.settle();
        self.seen.take_keys()
    }

    fn runtime_toml(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.join("state/cabbie/runtime.toml")).ok()
    }
}

/// Whether `keys` presses `name`.
fn presses(keys: &[(u16, i32)], name: &str) -> bool {
    keys.contains(&(code(name), 1))
}
