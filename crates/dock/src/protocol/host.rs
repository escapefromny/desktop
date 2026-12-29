//! Host to program: what to show, and answers to what the program asked.
use serde_json::{Value, json};

use super::error::{DecodeError, EncodeError};
use super::fields::Obj;
use super::line::{checked, message_type, parse_line, unknown_type, with_type};
use super::menu::MenuEntry;
use super::page::{DISPLAYS, Display, Page, VIEWS, View, name_of};
use super::state::{Config, Screen};
use super::tiles::Tile;

#[derive(Clone, Debug, PartialEq)]
pub enum HostMessage {
    /// The host's first line, always.
    Hello {
        version: u32,
    },
    Config(Config),
    Screen(Screen),
    /// Everything the dock shows, in order.
    Tiles(Vec<Tile>),
    /// What a stack holds now, and how it opens.
    Stack {
        view: View,
        display: Display,
        page: Page,
    },
    /// The folder an open grid went into (`enter-folder`).
    Subfolder(Page),
    /// The answer to `ask-menu`.
    Menu {
        key: String,
        entries: Vec<MenuEntry>,
    },
    /// Make room before this tile for something being dragged in; `None`
    /// closes it.
    Gap(Option<u32>),
    /// Close any menu or stack at once.
    Close,
    /// The host launched this tile's app.
    Launched {
        key: String,
    },
    /// Answer with `pong` once everything before it is handled.
    Ping {
        id: u32,
    },
}

/// Decodes one line from the host (without its `\n`).
pub fn decode_host(line: &[u8]) -> Result<HostMessage, DecodeError> {
    let map = parse_line(line)?;
    let o = Obj::top(&map);
    Ok(match message_type(&map)? {
        "hello" => HostMessage::Hello {
            version: o.uint("version", 0, u32::MAX)?,
        },
        "config" => HostMessage::Config(Config::decode(&o)?),
        "screen" => HostMessage::Screen(Screen::decode(&o)?),
        "tiles" => HostMessage::Tiles(o.list("tiles", Tile::decode)?),
        "stack" => HostMessage::Stack {
            view: o.choice("view", &VIEWS)?,
            display: o.choice("display", &DISPLAYS)?,
            page: Page::decode(&o.obj("page")?)?,
        },
        "subfolder" => HostMessage::Subfolder(Page::decode(&o.obj("page")?)?),
        "menu" => HostMessage::Menu {
            key: o.key("key")?,
            entries: o.list("entries", MenuEntry::decode)?,
        },
        "gap" => HostMessage::Gap(o.nullable_uint("place", 0, u32::MAX)?),
        "close" => HostMessage::Close,
        "launched" => HostMessage::Launched { key: o.key("key")? },
        "ping" => HostMessage::Ping {
            id: o.uint("id", 0, u32::MAX)?,
        },
        other => return Err(unknown_type(other, "host to program")),
    })
}

impl HostMessage {
    /// Its `type`.
    pub fn name(&self) -> &'static str {
        match self {
            HostMessage::Hello { .. } => "hello",
            HostMessage::Config(_) => "config",
            HostMessage::Screen(_) => "screen",
            HostMessage::Tiles(_) => "tiles",
            HostMessage::Stack { .. } => "stack",
            HostMessage::Subfolder(_) => "subfolder",
            HostMessage::Menu { .. } => "menu",
            HostMessage::Gap(_) => "gap",
            HostMessage::Close => "close",
            HostMessage::Launched { .. } => "launched",
            HostMessage::Ping { .. } => "ping",
        }
    }

    fn fields(&self) -> Value {
        match self {
            HostMessage::Hello { version } => json!({"version": version}),
            HostMessage::Config(config) => config.encode(),
            HostMessage::Screen(screen) => screen.encode(),
            HostMessage::Tiles(tiles) => {
                json!({"tiles": tiles.iter().map(Tile::encode).collect::<Vec<_>>()})
            }
            HostMessage::Stack {
                view,
                display,
                page,
            } => json!({
                "view": name_of(&VIEWS, *view), "display": name_of(&DISPLAYS, *display), "page": page.encode(),
            }),
            HostMessage::Subfolder(page) => json!({"page": page.encode()}),
            HostMessage::Menu { key, entries } => {
                json!({"key": key, "entries": entries.iter().map(MenuEntry::encode).collect::<Vec<_>>()})
            }
            HostMessage::Gap(place) => json!({"place": place}),
            HostMessage::Close => json!({}),
            HostMessage::Launched { key } => json!({"key": key}),
            HostMessage::Ping { id } => json!({"id": id}),
        }
    }

    /// The line to write, without its `\n`.
    pub fn encode(&self) -> Result<String, EncodeError> {
        checked(&with_type(self.name(), self.fields()), decode_host)
    }
}
