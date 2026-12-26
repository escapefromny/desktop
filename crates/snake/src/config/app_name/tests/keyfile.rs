use crate::config::app_name::keyfile::KeyFile;

const G: &str = "Desktop Entry";

fn langs(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

/// `Name` localized for `de_DE.UTF-8` (GLib's list for it), or the load
/// failing.
fn name_de(data: &[u8]) -> Result<Option<String>, ()> {
    let kf = KeyFile::parse(data).ok_or(())?;
    let l = langs(&["de_DE.UTF-8", "de_DE", "de.UTF-8", "de", "C"]);
    Ok(kf.locale_string(G, "Name", &l, |_| None))
}

#[test]
fn values_keep_trailing_and_lose_leading_whitespace() {
    assert_eq!(
        name_de(b"[Desktop Entry]\nName=Foo  \n"),
        Ok(Some("Foo  ".into()))
    );
    assert_eq!(name_de(b"[Desktop Entry]\nName= x\n"), Ok(Some("x".into())));
    assert_eq!(
        name_de(b"[Desktop Entry]\nName[de] =Z\n"),
        Ok(Some("Z".into())),
        "space before = is dropped"
    );
}

#[test]
fn the_last_duplicate_key_wins_and_duplicate_groups_merge() {
    assert_eq!(
        name_de(b"[Desktop Entry]\nName=First\nName=Second\n"),
        Ok(Some("Second".into()))
    );
    let merged = b"[Desktop Entry]\nName=A\n[X]\nk=v\n[Desktop Entry]\nName[de]=B\n";
    assert_eq!(name_de(merged), Ok(Some("B".into())));
}

#[test]
fn a_translation_that_cannot_be_read_falls_through() {
    assert_eq!(
        name_de(b"[Desktop Entry]\nName[de]=Bad\\q\nName=Good\n"),
        Ok(Some("Good".into()))
    );
    assert_eq!(
        name_de(b"[Desktop Entry]\nName[de]=\xff\nName=U\n"),
        Ok(Some("U".into())),
        "not UTF-8"
    );
}

#[test]
fn escapes_are_undone_and_unknown_or_dangling_ones_fail() {
    assert_eq!(
        name_de(b"[Desktop Entry]\nName=a\\sb\\tc\\nd\\re\\\\f\n"),
        Ok(Some("a b\tc\nd\re\\f".into()))
    );
    assert_eq!(name_de(b"[Desktop Entry]\nName=a\\;b\n"), Ok(None));
    assert_eq!(name_de(b"[Desktop Entry]\nName=a\\\n"), Ok(None));
}

#[test]
fn an_empty_translation_is_a_translation() {
    assert_eq!(
        name_de(b"[Desktop Entry]\nName[de]=\nName=E\n"),
        Ok(Some(String::new()))
    );
}

#[test]
fn layout_glib_accepts() {
    assert_eq!(
        name_de(b"  [Desktop Entry]\n  Name=Lead\n"),
        Ok(Some("Lead".into()))
    );
    assert_eq!(
        name_de(b"# c\n\n[Desktop Entry]\nName=C\n"),
        Ok(Some("C".into()))
    );
    assert_eq!(
        name_de(b"[Desktop Entry]\r\nName=CR\r\n"),
        Ok(Some("CR".into()))
    );
    assert_eq!(
        name_de(b"[Desktop Entry] \t\nName=x\n"),
        Ok(Some("x".into())),
        "blanks after ]"
    );
    assert_eq!(
        name_de(b"[Desktop Entry]\nNa me=x\nName=y"),
        Ok(Some("y".into())),
        "space inside a key, no final newline"
    );
    assert_eq!(
        name_de(b"[Desktop Entry]\nName[]=x\nName=y\n"),
        Ok(Some("y".into()))
    );
    assert_eq!(
        name_de(b"[Desktop Entry]\nName[de_DE@euro]=x\nName=y\n"),
        Ok(Some("y".into()))
    );
}

#[test]
fn files_glib_refuses_to_load() {
    for bad in [
        &b"[Desktop Entry]\nName=a\njunk line\n"[..],
        b"[Desktop Entry]\nName [de] = X\n",
        b"[Desktop Entry]\nName[de DE]=x\n",
        b"[Desktop Entry]\n=x\n",
        b"[Desktop Entry]\nNa]me=x\n",
        b"[Desktop Entry]\nName[de]x=y\n",
        b"[Desktop Entry]\n Name =ok\n x=1\n=y\n",
        b"Name=x\n[Desktop Entry]\nName=y\n",
        b"[Desktop Entry\nName=x\n",
        b"[Desk]top]\nk=v\n",
        b"[Desk[top]\nk=v\n",
        b"[]\nk=v\n",
    ] {
        assert_eq!(name_de(bad), Err(()), "{:?}", String::from_utf8_lossy(bad));
    }
}

#[test]
fn the_start_group_is_the_first() {
    let kf = KeyFile::parse(b"# x\n[Other]\n[Desktop Entry]\nName=y\n").unwrap();
    assert_eq!(kf.start_group(), "Other");
    assert_eq!(KeyFile::parse(b"").unwrap().start_group(), "");
}

#[test]
fn booleans_as_glib_reads_them() {
    for (v, want) in [
        ("true", true),
        ("true  ", true),
        ("1", true),
        (" true", true),
        ("True", false),
        ("yes", false),
        ("false", false),
        ("0", false),
    ] {
        let kf = KeyFile::parse(format!("[Desktop Entry]\nHidden={v}\n").as_bytes()).unwrap();
        assert_eq!(kf.boolean(G, "Hidden"), want, "{v:?}");
    }
    assert!(!KeyFile::parse(b"[Desktop Entry]\n")
        .unwrap()
        .boolean(G, "Hidden"));
}

#[test]
fn locale_string_takes_languages_in_order_then_the_fallback() {
    let kf = KeyFile::parse(b"[Desktop Entry]\nName=Plain\nName[de]=De\nName[fr]=Fr\n").unwrap();
    assert_eq!(
        kf.locale_string(G, "Name", &langs(&["fr", "de"]), |_| None)
            .as_deref(),
        Some("Fr")
    );
    assert_eq!(
        kf.locale_string(G, "Name", &langs(&["it", "de"]), |_| None)
            .as_deref(),
        Some("De")
    );
    assert_eq!(
        kf.locale_string(G, "Name", &langs(&["it"]), |_| None)
            .as_deref(),
        Some("Plain")
    );
    let fallback = kf.locale_string(G, "Name", &langs(&["it"]), |v| Some(format!("<{v}>")));
    assert_eq!(fallback.as_deref(), Some("<Plain>"));
    let translated = kf.locale_string(G, "Name", &langs(&["de"]), |_| {
        panic!("a Name[lang] wins over gettext")
    });
    assert_eq!(translated.as_deref(), Some("De"));
    assert_eq!(
        kf.locale_string(G, "Missing", &langs(&["de"]), |_| Some("x".into())),
        None
    );
    assert_eq!(
        kf.locale_string("Other", "Name", &langs(&["de"]), |_| None),
        None
    );
}
