use super::tests::*;
use super::*;
use crate::field::{self, Secret};
use crate::rows::{Act, Mark};
use crate::wifi::Wish;

fn network(name: &str, act: Act) -> Row {
    Row::Network { label: name.into(), note: String::new(), waves: 3, locked: true, mark: Mark::None, act }
}

fn asks(name: &str) -> Row {
    network(name, Act::AskPassword { ssid: name.into(), least: 8 })
}

fn joins(name: &str) -> Row {
    network(name, Act::Wifi(Wish::Join { ssid: name.into(), password: None }))
}

fn rows() -> Vec<Row> {
    vec![Row::Switch { label: "Wi-Fi".into(), on: true, act: Some(Act::Wifi(Wish::On(false))) }, joins("home"), asks("cafe"), asks("shop")]
}

fn wifi() -> Track {
    let mut t = bar();
    t.titles[2].source = Source::Rows(rows());
    t.press(VIEW);
    t.release(VIEW);
    t
}

fn click(t: &mut Track, row: usize) -> Effect {
    let p = on(t, 0, row);
    t.moved(p, Instant::now());
    t.press(p);
    t.release(p)
}

fn write(t: &mut Track, text: &str) {
    text.chars().for_each(|c| drop(t.type_key(&c.to_lowercase().to_string(), Some(&c.to_string()), Instant::now())));
}

fn labels(t: &Track) -> Vec<&str> {
    t.columns()[0].rows.iter().map(|r| if matches!(r, Row::Field(_)) { "FIELD" } else { r.label() }).collect()
}

#[test]
fn a_switch_and_a_known_network_leave_the_menu_open() {
    let mut t = wifi();
    assert_eq!(click(&mut t, 0), Effect::Say(Act::Wifi(Wish::On(false))));
    assert!(matches!(t.columns()[0].rows[0], Row::Switch { on: false, .. }), "it flips at once");
    assert_eq!(click(&mut t, 1), Effect::Say(Act::Wifi(Wish::Join { ssid: b"home".to_vec(), password: None })));
    assert_eq!(t.title(), Some(2));
}

#[test]
fn a_password_is_typed_and_sent() {
    let mut t = wifi();
    let now = Instant::now();
    assert_eq!(click(&mut t, 2), Effect::Redraw);
    assert_eq!(labels(&t), ["Wi-Fi", "home", "cafe", "FIELD", "shop"]);
    write(&mut t, "Pass w");
    assert_eq!(t.type_key("enter", Some("\n"), now), Effect::Nothing, "too short to be right");
    write(&mut t, "0rdX");
    t.type_key("backspace", Some("\u{8}"), now);
    for key in ["right", "tab", "f5"] {
        assert_eq!(t.type_key(key, None, now), Effect::Nothing);
    }
    let sent = Wish::Join { ssid: b"cafe".to_vec(), password: Some(Secret("Pass w0rd".into())) };
    assert_eq!(t.type_key("enter", None, now), Effect::Say(Act::Wifi(sent)));
    assert_eq!((labels(&t), t.title()), (vec!["Wi-Fi", "home", "cafe", "shop"], Some(2)));
}

#[test]
fn escape_leaves_the_field_first_and_then_the_menu() {
    let mut t = wifi();
    let now = Instant::now();
    click(&mut t, 2);
    assert_eq!((t.type_key("escape", None, now), t.title(), labels(&t).len()), (Effect::Redraw, Some(2), 4));
    assert_eq!(t.type_key("escape", None, now), Effect::Close);
    assert_eq!(t.paste("x"), Effect::Nothing);
}

#[test]
fn another_network_gets_the_field() {
    let mut t = wifi();
    click(&mut t, 2);
    write(&mut t, "secret");
    click(&mut t, 4);
    assert_eq!(labels(&t), ["Wi-Fi", "home", "cafe", "shop", "FIELD"]);
    assert_eq!(t.field().unwrap().text, Secret::default(), "without the other's password");
    click(&mut t, 2);
    assert_eq!(labels(&t), ["Wi-Fi", "home", "cafe", "FIELD", "shop"]);
}

#[test]
fn the_fields_buttons() {
    let mut t = wifi();
    click(&mut t, 2);
    t.paste("password1\n");
    let row = t.columns()[0].row(3);
    let middle = |r: Rect| spot(row.x + r.x + r.w / 2.0, row.y + r.y + r.h / 2.0);
    t.press(middle(field::eye(row)));
    assert_eq!(t.release(middle(field::eye(row))), Effect::Redraw);
    assert!(t.field().unwrap().plain);
    t.press(middle(field::join(row)));
    assert!(matches!(t.release(middle(field::join(row))), Effect::Say(Act::Wifi(Wish::Join { password: Some(_), .. }))));
}

#[test]
fn networks_come_and_go_but_not_while_a_password_is_typed() {
    let mut t = wifi();
    let now = Instant::now();
    let more = || Source::Rows([rows(), vec![asks("zoo")]].concat());
    // Lit by the keyboard: that row stays lit, wherever it goes.
    t.moved(AWAY, now);
    t.key("end", now);
    t.titles[2].source = Source::Rows(vec![rows()[0].clone(), asks("aaa"), joins("home"), asks("cafe"), asks("shop")]);
    t.renew();
    assert_eq!((labels(&t).len(), hot(&t)), (5, vec![Some(4)]));
    let wide = t.columns()[0].rect.w;
    t.titles[2].source = Source::Rows(rows());
    t.renew();
    assert_eq!((t.columns()[0].rect.w, hot(&t)), (wide, vec![Some(3)]));

    click(&mut t, 2);
    write(&mut t, "abc");
    t.titles[2].source = more();
    t.renew();
    assert_eq!(labels(&t), ["Wi-Fi", "home", "cafe", "FIELD", "shop"]);
    t.type_key("escape", None, now);
    t.renew();
    assert_eq!(labels(&t).last(), Some(&"zoo"));
}

#[test]
fn names_stay_put_when_the_check_mark_goes() {
    let mut t = wifi();
    let gutter = t.columns()[0].gutter;
    let up = Row::Network { label: "home".into(), note: String::new(), waves: 3, locked: true, mark: Mark::Check, act: Act::Wifi(Wish::Leave) };
    t.titles[2].source = Source::Rows(vec![rows()[0].clone(), up, asks("cafe"), asks("shop")]);
    t.renew();
    assert!(gutter > 0.0);
    assert_eq!(t.columns()[0].gutter, gutter);
}

#[test]
fn a_device_is_connected_with_the_menu_left_open() {
    use crate::bluetooth::Wish;
    let act = Act::Bluetooth(Wish::Connect("/a".into()));
    let device = Row::Choice { label: "a".into(), note: String::new(), mark: Mark::None, act: act.clone() };
    let mut t = wifi();
    t.titles[2].source = Source::Rows(vec![device]);
    t.renew();
    assert_eq!(click(&mut t, 0), Effect::Say(act));
    assert_eq!(t.title(), Some(2));
}
