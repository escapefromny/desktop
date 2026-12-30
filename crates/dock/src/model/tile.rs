//! The dock's tiles with their pictures made (by the reader, off the UI
//! thread).
use crate::art::cache::Cache;
use crate::art::face::{MAX_BEHIND, drawn, stack_face, within};
use crate::art::icons::{self, Icon, Icons};
use crate::geometry::magnify::TEXTURE;
use crate::log;
use crate::protocol::{self, AppState, Drag};

/// More tiles than any screen shows; past this they are left out (logged).
pub const MAX_TILES: usize = 500;

/// The longest stack face the face cache keeps, as its description (of what
/// is drawn of it): one with longer paths in it is made each time (its
/// icons are refused fast).
const MAX_FACE_KEY: usize = 16 * icons::MAX_PATH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App { state: AppState, files: bool },
    Separator,
    Stack,
}

#[derive(Clone, Debug)]
pub struct Tile {
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub icon: Option<Icon>,
    pub drag: Drag,
}

impl Tile {
    pub fn is_separator(&self) -> bool {
        self.kind == Kind::Separator
    }
}

/// The pictures a reader keeps between one `tiles` and the next: icons by
/// path, stack faces by what they show.
#[derive(Debug)]
pub struct Pictures {
    icons: Icons,
    faces: Cache<String, (Vec<Option<icons::Stamp>>, Option<Icon>)>,
}

impl Pictures {
    /// How many icons and faces it keeps.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> (usize, usize) {
        (self.icons.len(), self.faces.len())
    }
}

impl Default for Pictures {
    fn default() -> Pictures {
        Pictures {
            icons: icons::cache(),
            faces: Cache::new(64, icons::SPARE, |(_, icon)| icons::alone(icon)),
        }
    }
}

fn face_stamps(face: &protocol::Face) -> Vec<Option<icons::Stamp>> {
    match face {
        protocol::Face::Icon { icon, glyph, .. } => {
            let mut out = vec![icons::stamp(icon)];
            if let Some(g) = glyph {
                out.push(icons::stamp(&g.icon));
            }
            out
        }
        protocol::Face::Pile { layers, .. } => {
            layers.iter().map(|l| icons::stamp(&l.icon)).collect()
        }
    }
}

/// The tiles with their pictures, at the largest size they are drawn on a
/// display of `scale`.
pub fn prepare(tiles: &[protocol::Tile], scale: f64, cache: &mut Pictures) -> Vec<Tile> {
    if tiles.len() > MAX_TILES {
        log::once(
            "too many tiles",
            format_args!(
                "{} tiles: the dock shows the first {MAX_TILES}",
                tiles.len()
            ),
        );
    }
    let px = icons::pixels(TEXTURE, scale);
    // Counted whether or not a face is kept from before, so the same tiles
    // always give the same pictures.
    let mut behind = MAX_BEHIND;
    let tile = |t: &protocol::Tile| match t {
        protocol::Tile::App {
            key,
            name,
            icon,
            state,
            normalize,
            files,
            drag,
        } => Tile {
            key: key.clone(),
            name: name.clone(),
            kind: Kind::App {
                state: *state,
                files: *files,
            },
            icon: icons::cached(&mut cache.icons, icon, px, *normalize),
            drag: *drag,
        },
        protocol::Tile::Separator { key } => Tile {
            key: key.clone(),
            name: String::new(),
            kind: Kind::Separator,
            icon: None,
            drag: Drag::None,
        },
        protocol::Tile::Stack {
            key,
            name,
            face,
            drag,
        } => Tile {
            key: key.clone(),
            name: name.clone(),
            kind: Kind::Stack,
            drag: *drag,
            icon: {
                // A pile cut to what is drawn is kept, however long it came.
                let face = within(drawn(face), &mut behind);
                let key = format!("{px} {face:?}");
                if key.len() > MAX_FACE_KEY {
                    stack_face(&face, px)
                } else {
                    let stamps = face_stamps(&face);
                    cache
                        .faces
                        .get_if(
                            key,
                            |(was, _)| *was == stamps,
                            || (stamps.clone(), stack_face(&face, px)),
                        )
                        .1
                }
            },
        },
    };
    tiles.iter().take(MAX_TILES).map(tile).collect()
}
