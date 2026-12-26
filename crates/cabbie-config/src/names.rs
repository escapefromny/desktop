//! Macros for the closed vocabularies in the config: enums whose variants
//! have fixed config names, and small bit sets of them.

/// Defines a fieldless enum whose variants have config names, with `ALL`,
/// `name`, `from_name` (exact) and `from_name_ignore_case`.
macro_rules! named_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $Enum:ident {
            $( $(#[$vmeta:meta])* $Var:ident = $name:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        $vis enum $Enum {
            $( $(#[$vmeta])* $Var ),+
        }

        impl $Enum {
            /// Every variant, in declaration order.
            pub const ALL: &'static [$Enum] = &[$($Enum::$Var),+];

            /// Every name, in declaration order.
            pub const NAMES: &'static [&'static str] = &[$($name),+];

            /// The name used in config files and on D-Bus.
            pub const fn name(self) -> &'static str {
                match self {
                    $($Enum::$Var => $name),+
                }
            }

            /// The variant with exactly this name.
            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.name() == name)
            }

            /// The variant with this name, ignoring ASCII case.
            pub fn from_name_ignore_case(name: &str) -> Option<Self> {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|v| v.name().eq_ignore_ascii_case(name))
            }

            /// Every name, in declaration order, joined with `, ` for messages.
            #[allow(dead_code)]
            pub(crate) fn names_list() -> String {
                Self::ALL
                    .iter()
                    .map(|v| v.name())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }

        impl std::fmt::Display for $Enum {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.name())
            }
        }
    };
}

/// Defines a bit set over a [`named_enum!`] enum with at most `bits` variants.
macro_rules! named_set {
    ($(#[$meta:meta])* $vis:vis struct $Set:ident($bits:ty) of $Enum:ident;) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        $vis struct $Set($bits);

        const _: () = assert!($Enum::ALL.len() <= <$bits>::BITS as usize);

        impl $Set {
            /// The empty set.
            pub const EMPTY: $Set = $Set(0);

            const fn bit(item: $Enum) -> $bits {
                1 << (item as u32)
            }

            /// The set of every variant.
            pub fn all() -> Self {
                $Enum::ALL.iter().copied().collect()
            }

            /// Whether `item` is in the set.
            pub const fn contains(self, item: $Enum) -> bool {
                self.0 & Self::bit(item) != 0
            }

            /// Adds `item`; returns false if it was already present.
            pub fn insert(&mut self, item: $Enum) -> bool {
                let had = self.contains(item);
                self.0 |= Self::bit(item);
                !had
            }

            /// Removes `item`; returns false if it was absent.
            pub fn remove(&mut self, item: $Enum) -> bool {
                let had = self.contains(item);
                self.0 &= !Self::bit(item);
                had
            }

            /// This set with `item` added.
            #[must_use]
            pub const fn with(self, item: $Enum) -> Self {
                $Set(self.0 | Self::bit(item))
            }

            /// Whether the set is empty.
            pub const fn is_empty(self) -> bool {
                self.0 == 0
            }

            /// The number of members.
            pub const fn len(self) -> usize {
                self.0.count_ones() as usize
            }

            /// The members, in declaration order.
            pub fn iter(self) -> impl Iterator<Item = $Enum> {
                $Enum::ALL.iter().copied().filter(move |&v| self.contains(v))
            }
        }

        impl Default for $Set {
            /// The empty set.
            fn default() -> Self {
                $Set::EMPTY
            }
        }

        impl FromIterator<$Enum> for $Set {
            fn from_iter<I: IntoIterator<Item = $Enum>>(iter: I) -> Self {
                let mut set = $Set::EMPTY;
                for item in iter {
                    set.insert(item);
                }
                set
            }
        }

        impl std::fmt::Debug for $Set {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_set().entries(self.iter().map(|v| v.name())).finish()
            }
        }
    };
}
