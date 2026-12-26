use crate::harvest::xml::{decode_entities, parse, Node, MAX_DEPTH};

#[test]
fn parses_elements_attributes_and_text() {
    let root = parse(r#"<a x="1" y='two'><b>hi</b><c/>tail</a>"#).unwrap();
    assert_eq!(root.name, "a");
    assert_eq!(root.attr("x"), Some("1"));
    assert_eq!(root.attr("y"), Some("two"));
    assert_eq!(root.attr("z"), None);
    let kids: Vec<&str> = root.elements().map(|e| e.name.as_str()).collect();
    assert_eq!(kids, ["b", "c"]);
    assert_eq!(root.elements().next().unwrap().text(), "hi");
    assert_eq!(root.text(), "tail");
}

#[test]
fn attributes_in_any_order_with_spaces_around_equals() {
    let root = parse("<a  b = \"1\"\n\tc='2' ></a >").unwrap();
    assert_eq!(root.attrs, vec![("b".into(), "1".into()), ("c".into(), "2".into())]);
}

#[test]
fn decodes_entities_and_character_references() {
    let root = parse(r#"<a v="&lt;Primary&gt;q &amp; &quot;x&quot; &apos;">&#65;&#x42;&#X43; &lt;ctrl&gt;</a>"#).unwrap();
    assert_eq!(root.attr("v"), Some("<Primary>q & \"x\" '"));
    assert_eq!(root.text(), "ABC <ctrl>");
    assert_eq!(decode_entities("…plain…", 0).unwrap(), "…plain…");
}

#[test]
fn rejects_bad_entities() {
    assert!(parse("<a>&nbsp;</a>").is_err());
    assert!(parse("<a>&lt</a>").is_err());
    assert!(parse("<a>& b</a>").is_err());
    assert!(parse("<a>&#0;</a>").is_err());
    assert!(parse("<a>&#xD800;</a>").is_err());
    assert!(parse("<a>&#99999999999;</a>").is_err());
    assert!(parse(r#"<a v="&bogus;"/>"#).is_err());
}

#[test]
fn cdata_is_text_and_merges_with_neighbours() {
    let root = parse("<a>x<![CDATA[<b> & ]]>y</a>").unwrap();
    assert_eq!(root.children, vec![Node::Text("x<b> & y".into())]);
}

#[test]
fn skips_comments_pis_and_doctype() {
    let doc = "<?xml version=\"1.0\"?>\n<!-- c1 -->\n<!DOCTYPE a [ <!ELEMENT a ANY> ]>\n<a><!-- <b/> --><?pi x?><c/></a>\n<!-- after -->\n";
    let root = parse(doc).unwrap();
    assert_eq!(root.elements().count(), 1);
    assert_eq!(root.text(), "");
}

#[test]
fn descendants_are_in_document_order() {
    let root = parse("<a><b><c/><d/></b><e/></a>").unwrap();
    let names: Vec<&str> = root.descendants().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["b", "c", "d", "e"]);
}

#[test]
fn non_ascii_text_and_names_survive() {
    let root = parse("<a label=\"Größe…\">Ünïcödé — ok</a>").unwrap();
    assert_eq!(root.attr("label"), Some("Größe…"));
    assert_eq!(root.text(), "Ünïcödé — ok");
}

#[test]
fn malformed_input_is_an_error_not_a_panic() {
    let bad = [
        "",
        "   ",
        "text",
        "<",
        "<a",
        "<a>",
        "<a></b>",
        "</a>",
        "<a/><b/>",
        "<a/>trailing",
        "<a x></a>",
        "<a x=1></a>",
        "<a x=\"1></a>",
        "<a x=\"1\" x=\"2\"></a>",
        "<a x=\"<\"></a>",
        "<a><!-- open</a>",
        "<a><![CDATA[ open</a>",
        "<?xml open",
        "<!DOCTYPE a [ <!ELEMENT a ANY>",
        "<a></a",
        "<>",
        "< a/>",
        "<![CDATA[x]]><a/>",
        "<a =\"1\"/>",
    ];
    for b in bad {
        assert!(parse(b).is_err(), "accepted {b:?}");
    }
}

#[test]
fn every_prefix_of_a_document_is_handled_without_panic() {
    let doc = crate::harvest::tests::support::fixture("menus.ui");
    for (i, _) in doc.char_indices() {
        let _ = parse(&doc[..i]);
    }
    assert!(parse(&doc).is_ok());
}

#[test]
fn nesting_is_bounded() {
    let ok = "<a>".repeat(MAX_DEPTH) + &"</a>".repeat(MAX_DEPTH);
    assert!(parse(&ok).is_ok());
    let deep = "<a>".repeat(MAX_DEPTH + 1) + &"</a>".repeat(MAX_DEPTH + 1);
    let e = parse(&deep).unwrap_err();
    assert_eq!(e.message, "elements nested too deeply");
    assert!(e.to_string().contains("at byte"));
}
