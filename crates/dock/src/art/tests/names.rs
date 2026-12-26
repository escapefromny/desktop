//! Text: names of any length and script, without fonts, and pages' controls.
use super::*;

#[test]
fn long_names_lose_their_middle() {
    let fits = |t: &str| t.chars().count() <= 9;
    assert_eq!(shorten("short", fits), "short");
    assert_eq!(shorten("abcdefghijklmnop", fits), "abcd…mnop");
    assert_eq!(shorten("abc", |_| false), "…");
    assert_eq!(shorten("", |_| false), "…");
    let huge = "x".repeat(1_000_000);
    let cut = shorten(&huge, |t| t.chars().count() <= 20);
    assert_eq!(cut.chars().count(), 20);
    let l = line(
        "A rather long file name <&> with more to it.pdf",
        13.0,
        120.0,
    );
    assert!(
        l.width <= 121.0 && l.width > 90.0 && l.text.contains('…'),
        "{l:?}"
    );
    assert!(!l.svg.contains("<text") && l.svg.contains("<path"));
    assert!(l.bitmap(2.0).is_some());
    assert_eq!(l.within(1000.0).text, l.text);
    assert!(l.within(60.0).width <= 61.0);
}

#[test]
fn any_name_makes_a_line() {
    for name in [
        "",
        " ",
        "\u{0}\u{7}\n\r\t",
        "\u{FFFE}\u{FFFF}",
        "שלום עולם, מסמך ארוך מאוד.txt",
        "مرحبا بالعالم",
        "😀🎉👩‍👩‍👧‍👦 party.png",
        "e\u{301}\u{301}\u{301}",
        "</text><script>",
        "]]><!--",
        &"\u{200B}".repeat(5000),
        &"長".repeat(3000),
    ] {
        let l = line(name, 12.0, 100.0);
        assert!(
            l.width >= 1.0 && l.width <= 101.0 && l.height >= 1.0,
            "{name:?}: {l:?}"
        );
        assert!(l.width.is_finite() && l.ascent.is_finite());
        let _ = l.bitmap(1.5);
    }
}

#[test]
fn with_no_fonts_a_line_is_empty_not_a_failure() {
    let none = resvg::usvg::Options::default();
    let l = line_in(&none, "Documents", 13.0, 100.0);
    assert_eq!((l.width, l.text.as_str()), (1.0, "Documents"));
    assert!(l.bitmap(1.0).is_some());
}

#[test]
fn xml_is_escaped_and_cleaned() {
    assert_eq!(xml_text("a<b>&c\u{0}\u{FFFF}d"), "a&lt;b&gt;&amp;c  d");
}

fn proto_page(n: usize, total: u32) -> Page {
    Page {
        key: "stack:/d".into(),
        title: "D".into(),
        uri: Some("file:///d".into()),
        kind: PageKind::Folder,
        usable: true,
        note: None,
        total,
        items: (0..n)
            .map(|i| Item {
                id: format!("file:///d/{i}"),
                label: format!("{i}"),
                icon: String::new(),
                does: Does::Open,
                fit: true,
            })
            .collect(),
    }
}

#[test]
fn a_page_says_what_is_left_out() {
    let mut cache = icons::cache();
    let p = prepare(
        &proto_page(20, 20),
        View::Fan,
        Display::Folder,
        1.0,
        &mut cache,
    );
    assert_eq!(
        (p.items.len(), p.control(13)),
        (13, Some("7 more in Files".into()))
    );
    assert_eq!(p.control(20), Some("Open in Files".into()));
    assert!(p.fan && !p.pile && p.items[0].label.bitmap.is_none());
    let g = prepare(
        &proto_page(3, 50),
        View::List,
        Display::Stack,
        2.0,
        &mut cache,
    );
    assert!(!g.fan && g.pile && g.items[0].label.bitmap.is_some());
    assert_eq!(
        (g.total, g.control(3)),
        (50, Some("47 more in Files".into()))
    );
    assert_eq!(control_text(false, false, 5, 1), None);
    assert_eq!(control_text(true, true, 20, 20), None);
    assert_eq!(
        control_text(true, true, 20, 19),
        Some("1 more in Applications".into())
    );
    assert_eq!(
        control_text(false, true, 1, 5),
        Some("Open in Files".into())
    );
    let l = g.loading("Inner", "file:///d/inner");
    assert_eq!(
        (l.note.as_deref(), l.uri.as_deref(), l.pile),
        (Some("Loading…"), Some("file:///d/inner"), true)
    );
}

#[test]
fn a_long_name_is_cut_before_it_is_measured() {
    use std::cell::Cell;
    let longest = Cell::new(0);
    let fits = |t: &str| {
        longest.set(longest.get().max(t.chars().count()));
        t.chars().count() <= 30
    };
    let cut = shorten(&"y".repeat(1_000_000), fits);
    assert_eq!(cut.chars().count(), 30);
    // Its head and tail, and the "…" between them.
    assert_eq!(longest.get(), text::MAX_CHARS + 1);
    longest.set(0);
    let exact = "z".repeat(text::MAX_CHARS);
    assert_eq!(shorten(&exact, fits).chars().count(), 30);
    assert_eq!(
        longest.get(),
        text::MAX_CHARS,
        "not cut when it is no longer"
    );
}
