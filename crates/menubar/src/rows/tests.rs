use super::*;

fn item(label: &str) -> Item {
    Item { id: format!("id-{label}"), label: label.into(), enabled: true, ..Item::default() }
}

fn of(kind: Kind) -> Item {
    Item { kind, enabled: true, ..Item::default() }
}

#[test]
fn what_each_kind_of_item_does() {
    let items = [
        Item { action: "app.new".into(), ..item("New") },
        Item { url: "https://x".into(), ..item("Site") },
        Item { exec: "true".into(), ..item("Run") },
        Item { accel: "<Primary>c".into(), ..item("Copy") },
        Item { action: "app.no".into(), enabled: false, ..item("No") },
    ];
    let rows = rows("k:file", "Files", &items);
    let acts: Vec<_> = rows.iter().map(|r| match r {
        Row::Item { act, .. } => act.clone(),
        _ => panic!("{r:?}"),
    }).collect();
    assert_eq!(acts[0], Some(Act::Daemon { menu: "k:file".into(), id: "id-New".into(), action: "app.new".into() }));
    assert_eq!(acts[1..], [Some(Act::Url("https://x".into())), Some(Act::Exec("true".into())), None, None]);
    assert!(matches!(&rows[3], Row::Item { keys, .. } if keys == "Ctrl+C"), "a dimmed item still shows its key");
    assert!(rows[0].live() && !rows[3].live());
}

#[test]
fn marks_show_only_when_on() {
    let toggle = |kind: &str, on| Item { toggle_type: kind.into(), toggle_state: on, ..item("t") };
    let rows = rows("m", "", &[toggle("checkmark", true), toggle("radio", true), toggle("checkmark", false), toggle("", true)]);
    let marks: Vec<_> = rows.iter().map(|r| if let Row::Item { mark, .. } = r { *mark } else { panic!() }).collect();
    assert_eq!(marks, [Mark::Check, Mark::Dot, Mark::None, Mark::None]);
}

#[test]
fn separators_never_lead_trail_or_double() {
    let s = || of(Kind::Separator);
    let r = rows("m", "", &[s(), item("a"), s(), s(), item("b"), s()]);
    assert_eq!(r.iter().map(Row::label).collect::<Vec<_>>(), ["a", "", "b"]);
    assert!(rows("m", "", &[s(), s()]).is_empty());
}

#[test]
fn builtins_are_named_and_dimmed() {
    let b = |name: &str, label: &str| Item { builtin: name.into(), label: label.into(), ..of(Kind::Builtin) };
    let r = rows("m", "Files", &[b("hide-app", ""), b("quit-app", "Quit Files"), b("window-management", ""), b("app-extension", ""), b("later", "")]);
    assert_eq!(
        r.iter().map(Row::label).collect::<Vec<_>>(),
        ["Hide Files", "Quit Files", "", "Minimize", "Maximize", "", "Always on Top", "On All Workspaces"]
    );
    assert!(r.iter().all(|r| !r.live()));
}

#[test]
fn submenus_carry_their_rows_or_say_whom_to_ask() {
    let with = Item { label: "With".into(), children: vec![Item { action: "a".into(), ..item("in") }], submenu_id: "d:4".into(), ..of(Kind::Submenu) };
    let ask = Item { label: "Ask".into(), submenu_id: "g:2".into(), ..of(Kind::Submenu) };
    let hollow = Item { label: "Hollow".into(), ..of(Kind::Submenu) };
    let r = rows("k:view", "", &[with, ask, hollow]);
    let Row::Submenu { source: Source::Rows(inner), .. } = &r[0] else { panic!("{r:?}") };
    assert!(matches!(&inner[0], Row::Item { act: Some(Act::Daemon { menu, .. }), .. } if menu == "k:view"));
    assert!(matches!(&r[1], Row::Submenu { source: Source::Ask(id), .. } if id == "g:2"));
    assert_eq!(r[2], Row::note("Hollow"));
}

fn hosted<'a>(facts: Option<&'a Facts>) -> App<'a> {
    App { name: "Files", hosted: Some(facts) }
}

fn builtins(names: &[&str]) -> Vec<Item> {
    names.iter().map(|n| Item { builtin: (*n).into(), ..of(Kind::Builtin) }).collect()
}

#[test]
fn a_shell_brings_window_items_to_life() {
    let facts = Facts { maximized: true, above: true, workspace_count: 2, workspace_index: Some(1), monitor_count: 1, ..Facts::default() };
    let r = rows("m", hosted(Some(&facts)), &builtins(&["quit-app", "window-management", "fullscreen", "close-window"]));
    let act = |label: &str| r.iter().find_map(|r| match r {
        Row::Item { label: l, mark, act, .. } if l == label => Some((act.clone(), *mark)),
        _ => None,
    }).unwrap();
    assert_eq!(act("Quit"), (Some(Act::Window(WindowAct::QuitApp)), Mark::None));
    assert_eq!(act("Restore"), (Some(Act::Window(WindowAct::ToggleMaximize)), Mark::None));
    assert_eq!(act("Always on Top"), (Some(Act::Window(WindowAct::ToggleAbove)), Mark::Check));
    assert_eq!(act("Close Window").0, Some(Act::Window(WindowAct::CloseWindow)));
    let places: Vec<_> = r.iter().filter_map(|r| if let Row::Submenu { label, source: Source::Rows(rows) } = r { Some((label.as_str(), rows)) } else { None }).collect();
    assert_eq!(places.len(), 1, "one monitor is nowhere to move to");
    assert_eq!(places[0].0, "Move to Workspace");
    assert!(matches!(&places[0].1[0], Row::Item { act: Some(Act::Window(WindowAct::Workspace { index: 0 })), .. }));
    assert!(matches!(&places[0].1[1], Row::Item { act: None, mark: Mark::Check, .. }), "it is there now");
}

#[test]
fn without_a_window_only_the_apps_items_are_left() {
    let r = rows("m", hosted(None), &builtins(&["hide-app", "window-management", "fullscreen", "close-window", "quit-app"]));
    assert_eq!(r.iter().map(Row::label).collect::<Vec<_>>(), ["Hide Files", "Quit"]);
    assert!(r.iter().all(Row::live));
}

#[test]
fn a_shell_presses_the_keys_of_an_item_that_has_nothing_else() {
    let copy = Item { accel: "<Primary>c".into(), accel_display: "⌘C".into(), ..item("Copy") };
    let bare = item("Bare");
    let off = Item { enabled: false, ..copy.clone() };
    let r = rows("m", hosted(None), &[copy, bare, off]);
    let acts: Vec<_> = r.iter().map(|r| if let Row::Item { act, .. } = r { act.clone() } else { panic!() }).collect();
    assert_eq!(acts, [Some(Act::Keys("<Primary>c".into())), None, None]);
}
