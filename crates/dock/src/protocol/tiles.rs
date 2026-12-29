//! The dock's tiles, as the host tells them.
use serde_json::{Value, json};

use super::DecodeError;
use super::fields::{At, Obj};

type Result<T> = std::result::Result<T, DecodeError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppState {
    Stopped,
    Starting,
    Running,
}

const STATES: [(&str, AppState); 3] = [
    ("stopped", AppState::Stopped),
    ("starting", AppState::Starting),
    ("running", AppState::Running),
];

/// What dragging a tile does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    /// It stays.
    None,
    /// A pinned app: it moves among the pinned, and off the dock goes.
    Pinned,
    /// An app that is not pinned: dropped among the pinned, it joins them.
    Pin,
    /// A folder stack: it moves among the others, and off the dock goes.
    Stack,
    /// It has its place, but off the dock goes.
    Remove,
}

const DRAGS: [(&str, Drag); 5] = [
    ("none", Drag::None),
    ("pinned", Drag::Pinned),
    ("pin", Drag::Pin),
    ("stack", Drag::Stack),
    ("remove", Drag::Remove),
];

/// One picture of a stack's tile, in a square of side 1000.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub icon: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    /// Degrees, clockwise.
    pub rotation: f64,
}

/// A stack tile's picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    /// A folder icon, maybe with a glyph on it (the Applications stack).
    Icon {
        icon: String,
        glyph: Option<Layer>,
        dimmed: bool,
    },
    /// The first few items, piled.
    Pile { layers: Vec<Layer>, dimmed: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tile {
    /// An app, the Trash or Show Apps: an icon the host acts on.
    App {
        key: String,
        name: String,
        /// An icon file's path; empty for none.
        icon: String,
        state: AppState,
        /// Draw the icon normalized (`dock-icon-normalize-skip` says not).
        normalize: bool,
        /// Files may be dropped on it.
        files: bool,
        drag: Drag,
    },
    Separator {
        key: String,
    },
    Stack {
        key: String,
        name: String,
        face: Face,
        drag: Drag,
    },
}

impl Tile {
    pub fn key(&self) -> &str {
        match self {
            Tile::App { key, .. } | Tile::Separator { key } | Tile::Stack { key, .. } => key,
        }
    }
}

fn state_name(state: AppState) -> &'static str {
    STATES
        .iter()
        .find(|(_, s)| *s == state)
        .map_or("stopped", |(name, _)| name)
}

fn drag_name(drag: Drag) -> &'static str {
    DRAGS
        .iter()
        .find(|(_, d)| *d == drag)
        .map_or("none", |(name, _)| name)
}

impl Layer {
    fn decode(at: At<'_>) -> Result<Layer> {
        let o = at.obj()?;
        Ok(Layer {
            icon: o.str("icon")?,
            x: o.number("x", f64::MIN, false)?,
            y: o.number("y", f64::MIN, false)?,
            size: o.number("size", 0.0, false)?,
            rotation: o.number("rotation", f64::MIN, false)?,
        })
    }

    fn encode(&self) -> Value {
        json!({"icon": self.icon, "x": self.x, "y": self.y, "size": self.size, "rotation": self.rotation})
    }
}

#[derive(Clone, Copy)]
enum FaceKind {
    Icon,
    Pile,
}

impl Face {
    fn decode(o: &Obj<'_>) -> Result<Face> {
        Ok(
            match o.choice(
                "kind",
                &[("icon", FaceKind::Icon), ("pile", FaceKind::Pile)],
            )? {
                FaceKind::Icon => {
                    let (icon, glyph) = (o.str("icon")?, o.nullable("glyph", Layer::decode)?);
                    Face::Icon {
                        icon,
                        glyph,
                        dimmed: o.bool("dimmed")?,
                    }
                }
                FaceKind::Pile => Face::Pile {
                    layers: o.list("layers", Layer::decode)?,
                    dimmed: o.bool("dimmed")?,
                },
            },
        )
    }

    fn encode(&self) -> Value {
        match self {
            Face::Icon {
                icon,
                glyph,
                dimmed,
            } => {
                json!({"kind": "icon", "icon": icon, "glyph": glyph.as_ref().map(Layer::encode), "dimmed": dimmed})
            }
            Face::Pile { layers, dimmed } => {
                json!({"kind": "pile", "layers": layers.iter().map(Layer::encode).collect::<Vec<_>>(), "dimmed": dimmed})
            }
        }
    }
}

#[derive(Clone, Copy)]
enum TileKind {
    App,
    Separator,
    Stack,
}

const TILE_KINDS: [(&str, TileKind); 3] = [
    ("app", TileKind::App),
    ("separator", TileKind::Separator),
    ("stack", TileKind::Stack),
];

impl Tile {
    pub(crate) fn decode(at: At<'_>) -> Result<Tile> {
        let o = at.obj()?;
        let kind = o.choice("kind", &TILE_KINDS)?;
        let key = o.key("key")?;
        Ok(match kind {
            TileKind::App => Tile::App {
                key,
                name: o.str("name")?,
                icon: o.str("icon")?,
                state: o.choice("state", &STATES)?,
                normalize: o.bool("normalize")?,
                files: o.bool("files")?,
                drag: o.choice("drag", &DRAGS)?,
            },
            TileKind::Separator => Tile::Separator { key },
            TileKind::Stack => Tile::Stack {
                key,
                name: o.str("name")?,
                face: Face::decode(&o.obj("face")?)?,
                drag: o.choice("drag", &DRAGS)?,
            },
        })
    }

    pub(crate) fn encode(&self) -> Value {
        match self {
            Tile::App {
                key,
                name,
                icon,
                state,
                normalize,
                files,
                drag,
            } => json!({
                "kind": "app", "key": key, "name": name, "icon": icon,
                "state": state_name(*state), "normalize": normalize, "files": files,
                "drag": drag_name(*drag),
            }),
            Tile::Separator { key } => json!({"kind": "separator", "key": key}),
            Tile::Stack {
                key,
                name,
                face,
                drag,
            } => json!({
                "kind": "stack", "key": key, "name": name, "face": face.encode(),
                "drag": drag_name(*drag),
            }),
        }
    }
}
