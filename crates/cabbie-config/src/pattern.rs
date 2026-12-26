//! App, title and device patterns, and the named groups in `groups.toml`.
//!
//! A pattern is a regular expression, anchored (`^(?:…)$`) and
//! case-insensitive, compiled once when the config loads. Rust's `regex`
//! has no lookaround; express "A but not B" as `app = A` plus `not_app = B`.
//!
//! A group is either an app group, whose items are app patterns and app
//! rules (an app test combined with a title test), or a title group, whose
//! items are title patterns.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use regex::{Regex, RegexBuilder};

/// The focused window, as a focus source reports it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Focus {
    pub app_id: String,
    pub wm_class: String,
    pub title: String,
}

/// One compiled pattern.
#[derive(Clone, Debug)]
pub struct Pattern {
    source: String,
    regex: Regex,
}

impl Pattern {
    /// Compiles `source` anchored and case-insensitive. The source is first
    /// checked on its own, so it cannot close the anchoring group early
    /// (`a)|(b` is rejected rather than becoming `^(?:a)|(b)$`).
    pub fn new(source: &str) -> Result<Pattern, String> {
        if source.is_empty() {
            return Err("empty pattern".into());
        }
        let build = |s: &str| RegexBuilder::new(s).case_insensitive(true).build();
        build(source).map_err(|e| invalid(source, &e))?;
        let regex = build(&format!("^(?:{source})$")).map_err(|e| invalid(source, &e))?;
        Ok(Pattern {
            source: source.to_owned(),
            regex,
        })
    }

    /// The pattern as written.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Whether the whole of `text` matches, ignoring case.
    pub fn is_match(&self, text: &str) -> bool {
        self.regex.is_match(text)
    }
}

/// A one-line reason from a regex error, whose message spans several lines.
fn invalid(source: &str, e: &regex::Error) -> String {
    let message = e.to_string();
    let detail = message
        .lines()
        .find_map(|l| l.strip_prefix("error: "))
        .unwrap_or_else(|| message.lines().last().unwrap_or("invalid"));
    format!("invalid pattern `{source}`: {detail}")
}

named_enum! {
    /// What a group's patterns are tested against; also its section in
    /// `groups.toml`.
    pub enum GroupKind {
        /// Used under `app` and `not_app`.
        App = "app",
        /// Used under `title` and `not_title`.
        Title = "title",
    }
}

/// A named group from `groups.toml`, compiled once and shared by every
/// reference to it.
#[derive(Debug)]
pub struct Group {
    name: String,
    kind: GroupKind,
    matcher: Matcher,
}

impl Group {
    pub(crate) fn new(name: String, kind: GroupKind, matcher: Matcher) -> Self {
        Group {
            name,
            kind,
            matcher,
        }
    }

    /// The group's name, without `@`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether it is an app group or a title group.
    pub fn kind(&self) -> GroupKind {
        self.kind
    }

    /// What the group matches.
    pub fn matcher(&self) -> &Matcher {
        &self.matcher
    }
}

/// Every group, by name.
#[derive(Debug, Default, Clone)]
pub struct Groups(BTreeMap<String, Arc<Group>>);

impl Groups {
    pub(crate) fn insert(&mut self, group: Arc<Group>) {
        self.0.insert(group.name.clone(), group);
    }

    /// The group named `name` (without `@`).
    pub fn get(&self, name: &str) -> Option<&Arc<Group>> {
        self.0.get(name)
    }

    /// Every group, by name.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<Group>> {
        self.0.values()
    }
}

/// An alternative: one of a matcher's items.
#[derive(Debug)]
pub(crate) enum Item {
    Pattern(Pattern),
    Group(Arc<Group>),
    Rule(Rule),
}

/// An app rule: every given part must hold. Only in app position.
#[derive(Debug, Default)]
pub struct Rule {
    pub(crate) app: Option<Matcher>,
    pub(crate) not_app: Option<Matcher>,
    pub(crate) title: Option<Matcher>,
    pub(crate) not_title: Option<Matcher>,
}

impl Rule {
    /// The `app` part, if the rule has one.
    pub fn app(&self) -> Option<&Matcher> {
        self.app.as_ref()
    }

    /// The `not_app` part, if the rule has one.
    pub fn not_app(&self) -> Option<&Matcher> {
        self.not_app.as_ref()
    }

    /// The `title` part, if the rule has one.
    pub fn title(&self) -> Option<&Matcher> {
        self.title.as_ref()
    }

    /// The `not_title` part, if the rule has one.
    pub fn not_title(&self) -> Option<&Matcher> {
        self.not_title.as_ref()
    }

    fn matches(&self, focus: &Focus) -> bool {
        self.app.as_ref().is_none_or(|m| m.matches_app(focus))
            && self.not_app.as_ref().is_none_or(|m| !m.matches_app(focus))
            && self
                .title
                .as_ref()
                .is_none_or(|m| m.matches_text(&focus.title))
            && self
                .not_title
                .as_ref()
                .is_none_or(|m| !m.matches_text(&focus.title))
    }
}

/// Patterns, groups and app rules, any one of which may match.
#[derive(Debug)]
pub struct Matcher {
    items: Vec<Item>,
}

impl Matcher {
    pub(crate) fn new(items: Vec<Item>) -> Self {
        Matcher { items }
    }

    /// App matching: a pattern matches if it matches the wm_class or the
    /// app_id. An empty identifier is not tested, so with no focus at all
    /// no pattern matches. A rule also tests the title.
    pub fn matches_app(&self, focus: &Focus) -> bool {
        self.items.iter().any(|item| match item {
            Item::Pattern(p) => {
                (!focus.wm_class.is_empty() && p.is_match(&focus.wm_class))
                    || (!focus.app_id.is_empty() && p.is_match(&focus.app_id))
            }
            Item::Group(g) => g.matcher.matches_app(focus),
            Item::Rule(r) => r.matches(focus),
        })
    }

    /// Text matching, for title and device matchers. (The loader never
    /// puts app groups or app rules in those; app rules never match text.)
    pub fn matches_text(&self, text: &str) -> bool {
        self.items.iter().any(|item| match item {
            Item::Pattern(p) => p.is_match(text),
            Item::Group(g) => g.matcher.matches_text(text),
            Item::Rule(_) => false,
        })
    }

    /// The groups this matcher refers to directly.
    pub fn groups(&self) -> impl Iterator<Item = &Arc<Group>> {
        self.items.iter().filter_map(|item| match item {
            Item::Group(g) => Some(g),
            _ => None,
        })
    }

    /// The app rules this matcher holds directly (not through groups).
    pub fn rules(&self) -> impl Iterator<Item = &Rule> {
        self.items.iter().filter_map(|item| match item {
            Item::Rule(r) => Some(r),
            _ => None,
        })
    }

    /// The patterns this matcher holds directly (not through groups or rules).
    pub fn patterns(&self) -> impl Iterator<Item = &Pattern> {
        self.items.iter().filter_map(|item| match item {
            Item::Pattern(p) => Some(p),
            _ => None,
        })
    }
}
