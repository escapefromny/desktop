use super::*;

fn loc(line: usize, column: usize) -> Location {
    Location { line, column }
}

#[test]
fn location_of_offsets() {
    let text = "ab\ncdé\n\nx";
    assert_eq!(Location::of(text, 0), loc(1, 1));
    assert_eq!(Location::of(text, 1), loc(1, 2));
    assert_eq!(Location::of(text, 2), loc(1, 3), "the newline itself");
    assert_eq!(Location::of(text, 3), loc(2, 1));
    // 'é' is two bytes; the column counts characters.
    assert_eq!(Location::of(text, 5), loc(2, 3));
    assert_eq!(Location::of(text, 7), loc(2, 4));
    assert_eq!(Location::of(text, 8), loc(3, 1));
    assert_eq!(Location::of(text, 9), loc(4, 1));
}

#[test]
fn location_clamps_past_end_and_inside_characters() {
    let text = "é";
    assert_eq!(Location::of(text, 1), loc(1, 1), "inside the character");
    assert_eq!(Location::of(text, 2), loc(1, 2));
    assert_eq!(Location::of(text, 99), loc(1, 2));
    assert_eq!(Location::of("", 5), loc(1, 1));
}

#[test]
fn display_with_and_without_location() {
    let e = Error::at(Path::new("keys/a.toml"), "x\ny", 2, "bad");
    assert_eq!(e.to_string(), "keys/a.toml:2:1: bad");
    assert_eq!(e.location(), Some(loc(2, 1)));
    assert_eq!(e.reason(), "bad");
    assert_eq!(e.path(), Path::new("keys/a.toml"));
}

#[test]
fn errors_is_never_empty() {
    assert_eq!(Errors::new(Vec::new()), None);
    let one = Error::at(Path::new("a"), "", 0, "x");
    let two = Error::at(Path::new("b"), "", 0, "y");
    let errors = Errors::new(vec![one.clone(), two.clone()]).unwrap();
    assert_eq!(errors.len(), 2);
    assert!(!errors.is_empty());
    assert_eq!(errors.first(), &one);
    assert_eq!(errors.to_string(), "a:1:1: x\nb:1:1: y");
    assert_eq!((&errors).into_iter().count(), 2);
    assert_eq!(errors.iter().nth(1), Some(&two));
    assert_eq!(errors.into_vec(), [one, two]);
}

#[test]
fn diag_sorts_by_position_and_drops_exact_duplicates() {
    let text = "aaa\nbbb\nccc";
    let mut d = Diag::new(Path::new("f.toml"), text);
    d.error(9, "third");
    d.error(0, "first");
    d.error(4, "second b");
    d.error(4, "second a");
    d.error(9, "third");
    let lines: Vec<String> = d.finish().iter().map(ToString::to_string).collect();
    assert_eq!(
        lines,
        [
            "f.toml:1:1: first",
            "f.toml:2:1: second b",
            "f.toml:2:1: second a",
            "f.toml:3:2: third",
        ]
    );
}
