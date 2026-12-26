//! The random world the stuck-key property test (`stuck.rs`) draws from:
//! its PRNG, the keys, apps and keyboards, and a config that exercises
//! every timing path.
#![allow(dead_code)]

use std::sync::Arc;

use cabbie_config::{Config, KbType};
use cabbie_core::{DeviceId, DeviceInfo};

use crate::common::{GROUPS, config, keymap};

/// splitmix64: small, fast, good enough to explore with.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

pub const KEYS: &[&str] = &[
    "LEFTMETA",
    "RIGHTMETA",
    "LEFTALT",
    "RIGHTALT",
    "LEFTCTRL",
    "RIGHTCTRL",
    "LEFTSHIFT",
    "RIGHTSHIFT",
    "CAPSLOCK",
    "ENTER",
    "TAB",
    "GRAVE",
    "LEFT",
    "A",
    "C",
    "E",
    "J",
    "K",
    "N",
    "Q",
    "T",
    "U",
    "ESC",
    "SPACE",
    "KP1",
    "F13",
    "F15",
    "F16",
    "FN",
    "BACKSPACE",
];
pub const APPS: &[&str] = &[
    "org.gnome.Calculator",
    "firefox",
    "kitty",
    "remmina",
    "org.gnome.Nautilus",
];
pub const DEVICES: [DeviceId; 2] = [DeviceId(1), DeviceId(2)];

/// The config the property test runs on: two keymaps and two modmaps.
pub fn the_config() -> Arc<Config> {
    build(true)
}

/// [`the_config`] without the dead-key keymap and the plain modmap, so a
/// reload between the two changes the number of keymaps and modmaps and
/// moves every index (R-X-A-4).
pub fn the_small_config() -> Arc<Config> {
    build(false)
}

fn build(full: bool) -> Arc<Config> {
    let settings = "[timeouts]\nmultipurpose_ms = 300\ntap_interval_ms = 200\n\
        [[timeouts.override]]\nwhen = { app = \"firefox\" }\nsuspend_ms = 1000\npointer_recency_ms = 300\n\
        [state.dk]\ndefault = \"\"\nreset = \"next_key\"\n\
        [state.rename]\ndefault = true\nreset = \"app_change\"\n";
    let mut modmaps = String::from(
        "[[multipurpose]]\nname = \"mp\"\n[multipurpose.map]\n\
        CAPSLOCK = { tap = \"ESC\", hold = \"Cmd\" }\nENTER = { tap = \"ENTER\", hold = { raw = \"RIGHTCTRL\" } }\n",
    );
    if full {
        modmaps.push_str("[[modmap]]\nname = \"m\"\n[modmap.map]\nKP1 = \"F1\"\nF13 = \"F16\"\n");
    }
    let rows = [
        "\"Cmd-Tab\" = { bind = \"Alt-Tab\" }",
        "\"Shift-Cmd-Tab\" = { bind = \"Shift-Alt-Tab\" }",
        "\"Cmd-Left\" = \"Home\"",
        "\"Option-Left\" = \"Ctrl-Left\"",
        "\"Cmd-J\" = \"Ctrl-Right\"",
        "\"Cmd-K\" = [\"A\", { sleep_ms = 5 }, \"Shift-B\"]",
        "\"Cmd-T\" = { text = \"ok\" }",
        "\"Cmd-Q\" = { multitap = [\"F1\", \"Alt-F2\"] }",
        "\"Option-E\" = [{ unicode = \"´\" }, \"Shift-Left\", { set = \"dk\", value = \"´\" }]",
        "\"Cmd-E\" = \"ignore\"",
        "\"Cmd-U\" = \"pass\"",
        "\"Ctrl-C\" = \"launcher\"",
        "\"RawCtrl-A\" = \"F5\"",
        "\"Cmd-Grave\" = { latch = \"rename\", on = \"F2\", off = \"Ctrl-F3\", then = \"toggle\" }",
        "\"Shift-Cmd-N\" = [\"Ctrl-Shift-N\", { set = \"rename\", value = false }]",
    ]
    .join("\n");
    let dead = "E = { unicode = \"é\" }\nSpace = { unicode = \"$dk\" }\n\
        \"Cmd-Tab\" = [{ unicode = \"$dk\" }, { bind = \"Alt-Tab\" }, { set = \"dk\", value = \"\" }]";
    let dead = keymap("dead", "{ state = { dk = \"´\" } }", dead);
    let all = keymap("all", "{}", &rows);
    let mut files = vec![
        ("settings.toml", settings),
        ("groups.toml", GROUPS),
        ("modmaps/10.toml", modmaps.as_str()),
    ];
    if full {
        files.push(("keymaps/10.toml", dead.as_str()));
    }
    files.push(("keymaps/20.toml", all.as_str()));
    config(&files)
}

pub fn info(dev: DeviceId) -> DeviceInfo {
    let detected = if dev == DEVICES[0] {
        KbType::Apple
    } else {
        KbType::Windows
    };
    DeviceInfo {
        name: format!("cabbie-test kbd {}", dev.0),
        detected: Some(detected),
        keypad_excluded: false,
    }
}
