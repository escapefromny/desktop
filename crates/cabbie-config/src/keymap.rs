//! Keymaps, modmaps and multipurpose modmaps, each with its source for
//! diagnostics.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use crate::action::Action;
use crate::chord::{InputCombo, Role};
use crate::condition::Condition;
use crate::error::Location;
use crate::keys::Key;

/// Where a keymap or modmap table starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub(crate) path: Arc<Path>,
    pub(crate) location: Location,
}

impl Origin {
    /// The file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The table header's line and column.
    pub fn location(&self) -> Location {
        self.location
    }
}

impl fmt::Display for Origin {
    /// `path:line:column`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Location { line, column } = self.location;
        write!(f, "{}:{line}:{column}", self.path.display())
    }
}

/// One `[[keymap]]` table.
#[derive(Debug)]
pub struct Keymap {
    pub(crate) name: String,
    pub(crate) origin: Origin,
    pub(crate) when: Condition,
    pub(crate) map: BTreeMap<InputCombo, Action>,
}

impl Keymap {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    pub fn when(&self) -> &Condition {
        &self.when
    }

    /// The action for `combo`, if this keymap has an entry for it.
    pub fn get(&self, combo: &InputCombo) -> Option<&Action> {
        self.map.get(combo)
    }

    /// Every entry, ordered by combo.
    pub fn entries(&self) -> impl Iterator<Item = (&InputCombo, &Action)> {
        self.map.iter()
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether the keymap has no entries (a placeholder).
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// What a modmap turns a key into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModTarget {
    /// Another key, which then gets the role the device's role table gives
    /// it, if any.
    Key(Key),
    /// A role: the key acts as that modifier. Never a left-only role.
    Role(Role),
    /// `{ raw = "LEFTCTRL" }`: a modifier key held outside the role system.
    /// It emits itself and matches `Raw…` tokens on the left side of a
    /// keymap entry, never role rows (inventory gap G3). Always one of
    /// [`ModTarget::RAW_KEYS`].
    Raw(Key),
}

impl ModTarget {
    /// The keys a raw target may name: the eight modifier keys.
    pub const RAW_KEYS: [Key; 8] = [
        Key::LEFTCTRL,
        Key::RIGHTCTRL,
        Key::LEFTALT,
        Key::RIGHTALT,
        Key::LEFTSHIFT,
        Key::RIGHTSHIFT,
        Key::LEFTMETA,
        Key::RIGHTMETA,
    ];
}

/// A tap-and-hold key: `tap` when tapped, `hold` when held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Multipurpose {
    /// Always a literal key (inventory gap G4).
    pub tap: Key,
    pub hold: ModTarget,
}

/// What a modmap does to the keys it maps.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ModmapKind {
    /// `[[modmap]]`: each key becomes its target.
    Plain(BTreeMap<Key, ModTarget>),
    /// `[[multipurpose]]`: each key taps as one thing and holds as another.
    Multipurpose(BTreeMap<Key, Multipurpose>),
}

/// One `[[modmap]]` or `[[multipurpose]]` table.
#[derive(Debug)]
pub struct Modmap {
    pub(crate) name: String,
    pub(crate) origin: Origin,
    pub(crate) when: Condition,
    pub(crate) kind: ModmapKind,
}

impl Modmap {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    pub fn when(&self) -> &Condition {
        &self.when
    }

    pub fn kind(&self) -> &ModmapKind {
        &self.kind
    }

    /// Whether this modmap maps `key`.
    pub fn maps(&self, key: Key) -> bool {
        match &self.kind {
            ModmapKind::Plain(m) => m.contains_key(&key),
            ModmapKind::Multipurpose(m) => m.contains_key(&key),
        }
    }
}
