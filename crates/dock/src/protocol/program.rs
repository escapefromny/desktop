//! Program to host: what the user did on the dock, for the host to carry
//! out, and the answers to `hello` and `ping`.
use serde_json::{Map, Value, json};

use super::error::{DecodeError, EncodeError};
use super::fields::{At, Obj};
use super::line::{checked, message_type, parse_line, unknown_type, with_type};

#[derive(Clone, Debug, PartialEq)]
pub enum ProgramMessage {
    /// The program's first line, always.
    Hello { version: u32 },
    /// A tile was clicked.
    Click { key: String },
    /// Files (paths) were dropped on a tile that takes them.
    DropFiles { key: String, files: Vec<String> },
    /// A tile was right-clicked: the host answers with `menu`.
    AskMenu { key: String },
    /// A menu item was picked: its command, as the host sent it.
    Command {
        key: String,
        command: Map<String, Value>,
    },
    /// An item of an open stack was clicked (`does` is `open`).
    OpenItem { key: String, id: String },
    /// A grid went into a folder item (`does` is `folder`): the host answers
    /// with `subfolder`.
    EnterFolder {
        key: String,
        uri: String,
        title: String,
    },
    /// Show this folder in Files.
    ShowFolder { uri: String },
    /// Show the app grid.
    ShowApps,
    /// A tile was dragged to before `before`, or after the last of those it
    /// goes among (`null`).
    Arrange { key: String, before: Option<String> },
    /// A tile was dragged off the dock.
    Remove { key: String },
    /// Where the dock's background is in its window now.
    Shape {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    /// Everything before the `ping` with this id is handled.
    Pong { id: u32 },
}

/// Decodes one line from the program (without its `\n`).
pub fn decode_program(line: &[u8]) -> Result<ProgramMessage, DecodeError> {
    let map = parse_line(line)?;
    let o = Obj::top(&map);
    Ok(match message_type(&map)? {
        "hello" => ProgramMessage::Hello {
            version: o.uint("version", 0, u32::MAX)?,
        },
        "click" => ProgramMessage::Click { key: o.key("key")? },
        "drop-files" => ProgramMessage::DropFiles {
            key: o.key("key")?,
            files: o.list("files", At::str)?,
        },
        "ask-menu" => ProgramMessage::AskMenu { key: o.key("key")? },
        "command" => ProgramMessage::Command {
            key: o.key("key")?,
            command: o.command("command")?,
        },
        "open-item" => ProgramMessage::OpenItem {
            key: o.key("key")?,
            id: o.key("id")?,
        },
        "enter-folder" => ProgramMessage::EnterFolder {
            key: o.key("key")?,
            uri: o.key("uri")?,
            title: o.str("title")?,
        },
        "show-folder" => ProgramMessage::ShowFolder { uri: o.key("uri")? },
        "show-apps" => ProgramMessage::ShowApps,
        "arrange" => ProgramMessage::Arrange {
            key: o.key("key")?,
            before: o.nullable_key("before")?,
        },
        "remove" => ProgramMessage::Remove { key: o.key("key")? },
        "shape" => ProgramMessage::Shape {
            x: o.number("x", 0.0, false)?,
            y: o.number("y", 0.0, false)?,
            width: o.number("width", 0.0, false)?,
            height: o.number("height", 0.0, true)?,
        },
        "pong" => ProgramMessage::Pong {
            id: o.uint("id", 0, u32::MAX)?,
        },
        other => return Err(unknown_type(other, "program to host")),
    })
}

impl ProgramMessage {
    /// Its `type`.
    pub fn name(&self) -> &'static str {
        match self {
            ProgramMessage::Hello { .. } => "hello",
            ProgramMessage::Click { .. } => "click",
            ProgramMessage::DropFiles { .. } => "drop-files",
            ProgramMessage::AskMenu { .. } => "ask-menu",
            ProgramMessage::Command { .. } => "command",
            ProgramMessage::OpenItem { .. } => "open-item",
            ProgramMessage::EnterFolder { .. } => "enter-folder",
            ProgramMessage::ShowFolder { .. } => "show-folder",
            ProgramMessage::ShowApps => "show-apps",
            ProgramMessage::Arrange { .. } => "arrange",
            ProgramMessage::Remove { .. } => "remove",
            ProgramMessage::Shape { .. } => "shape",
            ProgramMessage::Pong { .. } => "pong",
        }
    }

    fn fields(&self) -> Value {
        match self {
            ProgramMessage::Hello { version } => json!({"version": version}),
            ProgramMessage::Click { key }
            | ProgramMessage::AskMenu { key }
            | ProgramMessage::Remove { key } => json!({"key": key}),
            ProgramMessage::Arrange { key, before } => json!({"key": key, "before": before}),
            ProgramMessage::DropFiles { key, files } => json!({"key": key, "files": files}),
            ProgramMessage::Command { key, command } => json!({"key": key, "command": command}),
            ProgramMessage::OpenItem { key, id } => json!({"key": key, "id": id}),
            ProgramMessage::EnterFolder { key, uri, title } => {
                json!({"key": key, "uri": uri, "title": title})
            }
            ProgramMessage::ShowFolder { uri } => json!({"uri": uri}),
            ProgramMessage::ShowApps => json!({}),
            ProgramMessage::Shape {
                x,
                y,
                width,
                height,
            } => json!({"x": x, "y": y, "width": width, "height": height}),
            ProgramMessage::Pong { id } => json!({"id": id}),
        }
    }

    /// The line to write, without its `\n`.
    pub fn encode(&self) -> Result<String, EncodeError> {
        checked(&with_type(self.name(), self.fields()), decode_program)
    }
}
