//! The closed vocabularies a `when` clause tests: keyboard types and app
//! contexts (keys.md, Roles and Focus and context).

named_enum! {
    /// How a keyboard's modifier keys map to roles.
    pub enum KbType {
        Apple = "apple",
        Windows = "windows",
        Ibm = "ibm",
        Chromebook = "chromebook",
    }
}

named_set! {
    /// A set of keyboard types.
    pub struct KbTypes(u8) of KbType;
}

named_enum! {
    /// What kind of app has focus: `remote` if it matches `@remotes`,
    /// otherwise `terminal` if it matches `@terminals`, otherwise `gui`.
    pub enum Context {
        Gui = "gui",
        Terminal = "terminal",
        Remote = "remote",
    }
}

named_set! {
    /// A set of contexts.
    pub struct Contexts(u8) of Context;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for &t in KbType::ALL {
            assert_eq!(KbType::from_name(t.name()), Some(t));
        }
        for &c in Context::ALL {
            assert_eq!(Context::from_name(c.name()), Some(c));
        }
        assert_eq!(KbType::ALL.len(), 4);
        assert_eq!(Context::ALL.len(), 3);
    }

    #[test]
    fn exact_names_are_case_sensitive() {
        assert_eq!(KbType::from_name("Apple"), None);
        assert_eq!(KbType::from_name_ignore_case("Apple"), Some(KbType::Apple));
        assert_eq!(Context::from_name("GUI"), None);
        assert_eq!(Context::from_name(""), None);
    }

    #[test]
    fn sets() {
        let set: KbTypes = [KbType::Ibm, KbType::Apple].into_iter().collect();
        assert_eq!(set.iter().collect::<Vec<_>>(), [KbType::Apple, KbType::Ibm]);
        assert!(!set.contains(KbType::Windows));
        assert_eq!(Contexts::all().len(), 3);
        assert_eq!(KbType::names_list(), "apple, windows, ibm, chromebook");
    }
}
