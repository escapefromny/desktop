//! What the focused window means (keys.md, Focus and context): its
//! context and the groups it matches, worked out once per focus change.

use std::fmt;

use cabbie_config::{Config, Context, Focus, GroupKind, KbType};

/// The group that makes an app a remote client.
pub const REMOTES: &str = "remotes";

/// The group that makes an app a terminal.
pub const TERMINALS: &str = "terminals";

/// The context of `focus`: `remote` if it matches `@remotes`, otherwise
/// `terminal` if it matches `@terminals`, otherwise `gui`. A missing group
/// matches nothing, and with no focus (all empty) no group matches.
pub fn resolve_context(config: &Config, focus: &Focus) -> Context {
    let matches = |name| {
        config
            .group(name)
            .is_some_and(|g| g.kind() == GroupKind::App && g.matcher().matches_app(focus))
    };
    if matches(REMOTES) {
        Context::Remote
    } else if matches(TERMINALS) {
        Context::Terminal
    } else {
        Context::Gui
    }
}

/// The app groups `focus` matches, by name.
pub fn matched_groups(config: &Config, focus: &Focus) -> Vec<String> {
    config
        .groups()
        .iter()
        .filter(|g| g.kind() == GroupKind::App && g.matcher().matches_app(focus))
        .map(|g| g.name().to_owned())
        .collect()
}

/// What diagnostics shows (keys.md, Lifecycle): the window, the device a
/// key last came from, its keyboard type, the context, the matched groups
/// and the active keymaps.
///
/// `Display` writes one `name: value` line per field; [`one_line`] writes
/// them on one line for the log.
///
/// [`one_line`]: ContextReport::one_line
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextReport {
    pub wm_class: String,
    pub app_id: String,
    pub title: String,
    /// The device a key last came from, or empty.
    pub device: String,
    pub kbtype: Option<KbType>,
    pub context: Context,
    pub groups: Vec<String>,
    /// The keymaps whose focus-dependent `when` parts hold for the device,
    /// by name, in evaluation order.
    pub keymaps: Vec<String>,
}

impl ContextReport {
    fn fields(&self) -> [(&'static str, String); 8] {
        [
            ("class", self.wm_class.clone()),
            ("app_id", self.app_id.clone()),
            ("title", self.title.clone()),
            ("device", self.device.clone()),
            (
                "kbtype",
                self.kbtype.map_or(String::new(), |k| k.to_string()),
            ),
            ("context", self.context.to_string()),
            ("groups", self.groups.join(", ")),
            ("keymaps", self.keymaps.join(", ")),
        ]
    }

    /// Every field on one line: `class="…" app_id="…" … keymaps="…"`.
    pub fn one_line(&self) -> String {
        self.fields()
            .iter()
            .map(|(k, v)| format!("{k}={v:?}"))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl fmt::Display for ContextReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (k, v) in self.fields() {
            writeln!(f, "{k}: {v}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cabbie_config::{Source, Sources};

    fn config(groups: &str) -> Config {
        let sources = Sources {
            groups: Some(Source::new("groups.toml", groups)),
            ..Sources::default()
        };
        Config::from_sources(&sources).unwrap()
    }

    fn focus(class: &str, id: &str, title: &str) -> Focus {
        Focus {
            app_id: id.into(),
            wm_class: class.into(),
            title: title.into(),
        }
    }

    const GROUPS: &str = "[app]\nremotes = [\"remmina\", \"both\"]\nterminals = [\"kitty\", \"both\"]\nbrowsers = [\"firefox\"]\n";

    #[test]
    fn remote_beats_terminal_beats_gui() {
        let cfg = config(GROUPS);
        assert_eq!(
            resolve_context(&cfg, &focus("Remmina", "", "")),
            Context::Remote
        );
        assert_eq!(
            resolve_context(&cfg, &focus("", "kitty", "")),
            Context::Terminal
        );
        assert_eq!(
            resolve_context(&cfg, &focus("both", "", "")),
            Context::Remote
        );
        assert_eq!(
            resolve_context(&cfg, &focus("firefox", "", "")),
            Context::Gui
        );
        assert_eq!(resolve_context(&cfg, &Focus::default()), Context::Gui);
    }

    #[test]
    fn missing_or_title_groups_never_make_a_context() {
        let cfg = config("[title]\nterminals = [\"kitty\"]\n");
        assert_eq!(resolve_context(&cfg, &focus("", "", "kitty")), Context::Gui);
        assert_eq!(
            resolve_context(&Config::default(), &focus("kitty", "kitty", "")),
            Context::Gui
        );
    }

    #[test]
    fn matched_groups_are_listed_by_name() {
        let cfg = config(GROUPS);
        assert_eq!(
            matched_groups(&cfg, &focus("both", "", "")),
            ["remotes", "terminals"]
        );
        assert!(matched_groups(&cfg, &Focus::default()).is_empty());
    }

    #[test]
    fn report_formats() {
        let r = ContextReport {
            wm_class: "firefox".into(),
            app_id: "org.mozilla.firefox".into(),
            title: "A \"tab\"".into(),
            device: "Apple Keyboard".into(),
            kbtype: Some(KbType::Apple),
            context: Context::Gui,
            groups: vec!["browsers".into(), "browsers_firefox".into()],
            keymaps: vec!["Firefox".into(), "General GUI".into()],
        };
        assert_eq!(
            r.to_string(),
            "class: firefox\napp_id: org.mozilla.firefox\ntitle: A \"tab\"\ndevice: Apple Keyboard\nkbtype: apple\ncontext: gui\ngroups: browsers, browsers_firefox\nkeymaps: Firefox, General GUI\n"
        );
        assert_eq!(
            r.one_line(),
            "class=\"firefox\" app_id=\"org.mozilla.firefox\" title=\"A \\\"tab\\\"\" device=\"Apple Keyboard\" kbtype=\"apple\" context=\"gui\" groups=\"browsers, browsers_firefox\" keymaps=\"Firefox, General GUI\""
        );
    }
}
