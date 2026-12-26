use super::*;

fn p(source: &str) -> Pattern {
    Pattern::new(source).unwrap_or_else(|e| panic!("{e}"))
}

fn focus(app_id: &str, wm_class: &str, title: &str) -> Focus {
    Focus {
        app_id: app_id.into(),
        wm_class: wm_class.into(),
        title: title.into(),
    }
}

fn group(name: &str, items: Vec<Item>) -> Arc<Group> {
    Arc::new(Group::new(name.into(), GroupKind::App, Matcher::new(items)))
}

#[test]
fn patterns_are_anchored() {
    let fire = p("fire");
    assert!(fire.is_match("fire"));
    assert!(!fire.is_match("firefox"));
    assert!(!fire.is_match("campfire"));
    assert!(!fire.is_match("a fire b"));
    let alt = p("a|b");
    assert!(alt.is_match("a") && alt.is_match("b"));
    assert!(!alt.is_match("ab"), "alternation is inside the anchors");
    assert!(p(".*fox").is_match("firefox"));
    assert!(p("firefox_.*").is_match("firefox_firefox"));
    assert!(
        !p("^fire").is_match("firefox"),
        "explicit anchors stay anchored"
    );
}

#[test]
fn patterns_ignore_case() {
    let ff = p("Firefox");
    for text in ["firefox", "FIREFOX", "FireFox"] {
        assert!(ff.is_match(text), "{text}");
    }
    assert!(p(".*ptyxis.*").is_match("org.gnome.Ptyxis"));
    assert!(p("écran").is_match("ÉCRAN"), "Unicode case folding");
}

#[test]
fn a_source_cannot_escape_the_anchors() {
    let e = Pattern::new("a)|(b").unwrap_err();
    assert!(e.starts_with("invalid pattern `a)|(b`: "), "{e}");
    assert!(Pattern::new(")|.*|(").is_err());
}

#[test]
fn invalid_patterns_get_one_line_reasons() {
    assert_eq!(Pattern::new("").unwrap_err(), "empty pattern");
    let e = Pattern::new("(").unwrap_err();
    assert!(e.starts_with("invalid pattern `(`: "), "{e}");
    assert!(!e.contains('\n'), "{e}");
    let lookahead = Pattern::new("jetbrains-(?!.*toolbox).*").unwrap_err();
    assert!(lookahead.contains("look-around"), "{lookahead}");
    assert_eq!(p("x+").source(), "x+");
}

#[test]
fn app_matching_tests_wm_class_and_app_id() {
    let m = Matcher::new(vec![Item::Pattern(p("firefox"))]);
    assert!(m.matches_app(&focus("firefox", "", "")));
    assert!(m.matches_app(&focus("", "Firefox", "")));
    assert!(m.matches_app(&focus("org.other", "firefox", "")));
    assert!(
        !m.matches_app(&focus("org.other", "other", "firefox")),
        "not the title"
    );
}

#[test]
fn empty_identifiers_are_never_tested() {
    let any = Matcher::new(vec![Item::Pattern(p(".*"))]);
    assert!(!any.matches_app(&Focus::default()));
    assert!(any.matches_app(&focus("", "x", "")));
    assert!(any.matches_text(""), "titles are tested even when empty");
}

#[test]
fn rules_combine_app_and_title() {
    let rule = Rule {
        app: Some(Matcher::new(vec![Item::Pattern(p("org.remmina.Remmina"))])),
        not_title: Some(Matcher::new(vec![Item::Pattern(p("Remmina Remote.*"))])),
        ..Rule::default()
    };
    let remotes = Matcher::new(vec![Item::Pattern(p("anydesk")), Item::Rule(rule)]);
    assert!(remotes.matches_app(&focus("", "anydesk", "")));
    assert!(remotes.matches_app(&focus("org.remmina.Remmina", "", "host - VNC")));
    assert!(!remotes.matches_app(&focus(
        "org.remmina.Remmina",
        "",
        "Remmina Remote Desktop Client"
    )));
    assert!(!remotes.matches_text("anything"), "rules never match text");
    assert!(remotes.matches_text("anydesk"), "patterns still match text");
}

#[test]
fn rules_show_their_parts() {
    let rule = Rule {
        app: Some(Matcher::new(vec![Item::Pattern(p("remmina"))])),
        not_title: Some(Matcher::new(vec![Item::Pattern(p("main"))])),
        ..Rule::default()
    };
    let m = Matcher::new(vec![
        Item::Pattern(p("anydesk")),
        Item::Rule(rule),
        Item::Group(group("g", vec![Item::Rule(Rule::default())])),
    ]);
    let rules: Vec<_> = m.rules().collect();
    assert_eq!(rules.len(), 1, "only the rules held directly");
    fn sources(m: Option<&Matcher>) -> Option<Vec<String>> {
        m.map(|m| m.patterns().map(|p| p.source().to_owned()).collect())
    }
    assert_eq!(sources(rules[0].app()), Some(vec!["remmina".to_owned()]));
    assert_eq!(sources(rules[0].not_app()), None);
    assert_eq!(sources(rules[0].title()), None);
    assert_eq!(sources(rules[0].not_title()), Some(vec!["main".to_owned()]));
    assert_eq!(m.patterns().count(), 1);
    assert_eq!(m.groups().count(), 1);
    assert_eq!(Matcher::new(vec![]).rules().count(), 0);
}

#[test]
fn groups_nest_and_share() {
    let firefox = group("browsers_firefox", vec![Item::Pattern(p("firefox"))]);
    let browsers = group(
        "browsers",
        vec![Item::Group(firefox.clone()), Item::Pattern(p("discord"))],
    );
    let m = Matcher::new(vec![Item::Group(browsers.clone())]);
    assert!(m.matches_app(&focus("", "Firefox", "")));
    assert!(m.matches_app(&focus("discord", "", "")));
    assert!(!m.matches_app(&focus("", "chrome", "")));
    assert_eq!(
        m.groups().map(|g| g.name()).collect::<Vec<_>>(),
        ["browsers"]
    );
    assert!(Arc::ptr_eq(
        browsers.matcher().groups().next().unwrap(),
        &firefox
    ));
    assert_eq!(
        browsers
            .matcher()
            .patterns()
            .map(Pattern::source)
            .collect::<Vec<_>>(),
        ["discord"]
    );

    assert_eq!(browsers.kind(), GroupKind::App);
}

#[test]
fn groups_table() {
    let mut groups = Groups::default();
    groups.insert(group("b", vec![]));
    groups.insert(group("a", vec![]));
    assert_eq!(
        groups.iter().map(|g| g.name()).collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert!(groups.get("a").is_some());
    assert!(groups.get("@a").is_none());
}
