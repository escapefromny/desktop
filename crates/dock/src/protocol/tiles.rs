//! The dock's own state, as the host tells it: the screen, the settings the
//! program follows, and the tiles.
use serde_json::{Value, json};

use super::fields::{At, Obj};
use super::{DecodeError, ICON_SIZE_MAX, ICON_SIZE_MIN, MAGNIFICATION_MAX, MAGNIFICATION_MIN};

type Result<T> = std::result::Result<T, DecodeError>;

/// The primary monitor, in logical pixels, and its work area from the
/// monitor's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    /// x, y, width, height.
    pub work: [f64; 4],
}

/// The settings the program follows itself; the host follows the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Resting icon size, 16 to 128.
    pub icon_size: u32,
    /// The size icons grow to, 0 for none, else 16 to 128.
    pub magnification: u32,
    pub show_indicators: bool,
    /// Bounce an app's tile while it starts.
    pub animate_opening: bool,
}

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
    },
    Separator {
        key: String,
    },
    Stack {
        key: String,
        name: String,
        face: Face,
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

impl Screen {
    pub(crate) fn decode(o: &Obj<'_>) -> Result<Screen> {
        let (width, height) = (
            o.number("width", 0.0, true)?,
            o.number("height", 0.0, true)?,
        );
        let scale = o.number("scale", 0.0, true)?;
        let work = o.list("work", |at| at.number(f64::MIN, false))?;
        let work: [f64; 4] = work
            .try_into()
            .map_err(|_| DecodeError::field("work", "expected 4 numbers"))?;
        for i in [2, 3] {
            if work[i] < 0.0 {
                return Err(DecodeError::field(
                    format!("work[{i}]"),
                    "expected a number at least 0",
                ));
            }
        }
        Ok(Screen {
            width,
            height,
            scale,
            work,
        })
    }

    pub(crate) fn encode(&self) -> Value {
        json!({"width": self.width, "height": self.height, "scale": self.scale, "work": self.work})
    }
}

impl Config {
    pub(crate) fn decode(o: &Obj<'_>) -> Result<Config> {
        let icon_size = o.uint("iconSize", ICON_SIZE_MIN, ICON_SIZE_MAX)?;
        let magnification = o.uint("magnification", 0, MAGNIFICATION_MAX)?;
        if magnification != 0 && magnification < MAGNIFICATION_MIN {
            let detail = format!("expected 0 or {MAGNIFICATION_MIN} to {MAGNIFICATION_MAX}");
            return Err(DecodeError::field("magnification", detail));
        }
        Ok(Config {
            icon_size,
            magnification,
            show_indicators: o.bool("showIndicators")?,
            animate_opening: o.bool("animateOpening")?,
        })
    }

    pub(crate) fn encode(&self) -> Value {
        json!({
            "iconSize": self.icon_size,
            "magnification": self.magnification,
            "showIndicators": self.show_indicators,
            "animateOpening": self.animate_opening,
        })
    }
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
            },
            TileKind::Separator => Tile::Separator { key },
            TileKind::Stack => Tile::Stack {
                key,
                name: o.str("name")?,
                face: Face::decode(&o.obj("face")?)?,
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
            } => json!({
                "kind": "app", "key": key, "name": name, "icon": icon,
                "state": state_name(*state), "normalize": normalize, "files": files,
            }),
            Tile::Separator { key } => json!({"kind": "separator", "key": key}),
            Tile::Stack { key, name, face } => {
                json!({"kind": "stack", "key": key, "name": name, "face": face.encode()})
            }
        }
    }
}
