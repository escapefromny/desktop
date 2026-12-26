//! Feature flags (keys.md, Features and settings). Every flag defaults to on.

named_enum! {
    /// A feature flag that keymaps can be gated on with `feature = "…"`.
    pub enum Feature {
        MacosGlobals = "macos_globals",
        TerminalErgo = "terminal_ergo",
        FinderMods = "finder_mods",
        EnterToRename = "enter_to_rename",
        BrowserShortcuts = "browser_shortcuts",
        VscodeShortcuts = "vscode_shortcuts",
        DialogErgo = "dialog_ergo",
        Level3LeftAlt = "level3_left_alt",
        UserA = "user_a",
        UserB = "user_b",
        UserC = "user_c",
        UserD = "user_d",
        UserE = "user_e",
        UserF = "user_f",
    }
}

named_set! {
    /// The set of features that are on.
    pub struct Features(u16) of Feature;
}

impl Features {
    /// The shipped defaults: every feature on.
    pub fn defaults() -> Self {
        Features::all()
    }

    /// Turns `feature` on or off.
    pub fn set(&mut self, feature: Feature, on: bool) {
        if on {
            self.insert(feature);
        } else {
            self.remove(feature);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourteen_features_all_on_by_default() {
        assert_eq!(Feature::ALL.len(), 14);
        let defaults = Features::defaults();
        for &f in Feature::ALL {
            assert!(defaults.contains(f), "{f}");
        }
    }

    #[test]
    fn set_turns_features_on_and_off() {
        let mut features = Features::defaults();
        features.set(Feature::DialogErgo, false);
        assert!(!features.contains(Feature::DialogErgo));
        assert!(features.contains(Feature::UserF));
        features.set(Feature::DialogErgo, false);
        assert!(!features.contains(Feature::DialogErgo));
        features.set(Feature::DialogErgo, true);
        assert_eq!(features, Features::defaults());
    }

    #[test]
    fn names_are_the_spec_names() {
        let names: Vec<_> = Feature::ALL.iter().map(|f| f.name()).collect();
        assert_eq!(
            names,
            [
                "macos_globals",
                "terminal_ergo",
                "finder_mods",
                "enter_to_rename",
                "browser_shortcuts",
                "vscode_shortcuts",
                "dialog_ergo",
                "level3_left_alt",
                "user_a",
                "user_b",
                "user_c",
                "user_d",
                "user_e",
                "user_f",
            ]
        );
        assert_eq!(Feature::from_name("nope"), None);
    }
}
