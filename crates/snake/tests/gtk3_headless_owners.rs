//! G1 against GTK3 menus and popovers by owner (fixture_gtk3_menu.py on
//! broadwayd, private buses): a popover that is not a menu button's (a
//! confirmation on a plain button, a context popover on a list) is never
//! listed or clicked (G1-8); a menu button's GtkMenu, which GTK 3.24 lists
//! directly under the button, is listed and clicked, never shown (G1-9).
//! Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test gtk3_headless_owners -- --ignored`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use atspi::gtk3::{
    flatten, item_id, Gtk3Error, Gtk3Item, Gtk3Menu, Gtk3MenuClient, ItemKind, MenuOrigin,
};
use atspi::{NodeRef, WindowInfo};
use atspi_support::{a11y, enabled, Display, Fixture, Harness, APP_ID, TITLE};

fn setup() -> Option<(Harness, Fixture)> {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return None;
    }
    let mut h = Harness::start(Display::Broadway)?;
    let f = h.spawn_fixture("gtk3_menu");
    Some((h, f))
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

async fn client(h: &Harness) -> Gtk3MenuClient {
    let session = zbus::connection::Builder::address(h.session_address.as_str())
        .unwrap()
        .build()
        .await
        .unwrap();
    Gtk3MenuClient::new(session)
}

fn win(pid: u32) -> WindowInfo {
    WindowInfo {
        window_id: 1,
        pid,
        app_id: APP_ID.into(),
        title: TITLE.into(),
    }
}

fn titles(menus: &[Gtk3Menu]) -> Vec<String> {
    menus.iter().map(|m| m.title.clone()).collect()
}

fn all_labels(menus: &[Gtk3Menu]) -> Vec<String> {
    menus
        .iter()
        .flat_map(|m| flatten(&m.items))
        .map(|i| i.label.clone())
        .collect()
}

fn render(items: &[Gtk3Item]) -> String {
    items
        .iter()
        .map(|i| {
            let m = i.mnemonic.map(|m| format!("_{m}")).unwrap_or_default();
            match &i.kind {
                ItemKind::Submenu(kids) => format!("{}{m}({})", i.label, render(kids)),
                _ => format!("{}{m}", i.label),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The one node named `label` under the fixture's frame, found with the
/// harness's own reads (not the code under test).
fn named(h: &Harness, pid: u32, label: &str) -> NodeRef {
    let c = a11y::connect(&h.a11y_address).unwrap();
    let ((bus, frame), _) = h.wait_frame(pid);
    let mut out = Vec::new();
    let mut todo = vec![frame];
    while let Some(path) = todo.pop() {
        if a11y::name(&c, &bus, &path).unwrap_or_default() == label {
            out.push(NodeRef::new(bus.clone(), path.clone()));
        }
        todo.extend(
            a11y::children(&c, &bus, &path)
                .unwrap_or_default()
                .into_iter()
                .filter(|(b, _)| *b == bus)
                .map(|(_, p)| p),
        );
    }
    assert_eq!(out.len(), 1, "{label}: {out:?}");
    out.remove(0)
}

/// Ends a test: nothing was shown, a11y is still off, clean and isolated
/// teardown.
fn finish(h: Harness, f: &Fixture) {
    let shown: Vec<_> = f
        .lines()
        .into_iter()
        .filter(|l| l.starts_with("shown"))
        .collect();
    assert!(shown.is_empty(), "something was shown: {shown:?}");
    assert!(!a11y::status(&h.session(), "IsEnabled").unwrap());
    h.shutdown().unwrap();
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn popovers_of_other_widgets_are_never_listed_or_clicked() {
    let Some((h, f)) = setup() else { return };
    let widget_labels = ["Really delete?", "Delete", "Rename Row", "Delete Row"];
    let nodes: Vec<_> = widget_labels.iter().map(|l| named(&h, f.pid, l)).collect();
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        for pass in ["first read", "focus"] {
            let snap = match pass {
                "focus" => c.focus_in(&w).await.unwrap(),
                _ => c.menus(&w).await.unwrap(),
            };
            let stats = snap.read.clone().unwrap();
            eprintln!("{pass}: {:?} {stats:?}", titles(&snap.menus));
            let t = titles(&snap.menus);
            for owner in ["Delete...", "Rows"] {
                assert!(!t.iter().any(|x| x == owner), "{pass}: {t:?}");
            }
            let labels = all_labels(&snap.menus);
            for l in widget_labels {
                assert!(!labels.iter().any(|x| x == l), "{pass}: {l} in {labels:?}");
            }
            for n in &nodes {
                assert_eq!(
                    c.click(&w, &item_id(n)).await,
                    Err(Gtk3Error::UnknownItem(n.path.clone())),
                    "{pass}: {n}"
                );
            }
            assert_eq!(stats.popovers_unowned, 2, "{pass}: confirm, context");
        }
    });
    // Nothing ran: no "confirm delete", no row action, nothing shown.
    assert_eq!(f.lines(), ["ready"]);
    finish(h, &f);
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn menu_buttons_gtk_menus_are_listed_and_clicked_never_shown() {
    let Some((h, f)) = setup() else { return };
    let tool_button = named(&h, f.pid, "ToolBtn");
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        let snap = c.menus(&w).await.unwrap();
        let stats = snap.read.clone().unwrap();
        eprintln!("{:?} {stats:?}", titles(&snap.menus));
        assert_eq!((stats.menus_unowned, stats.menus_failed), (0, 0));
        // The GtkMenuToolButton's arrow is a menu button GTK names "Menu".
        let mut menus = Vec::new();
        for (title, items) in [
            ("Classic", "Run Classic_c More Classic_m(Deep Classic_d)"),
            ("HandPopup", "Hand Item_h"),
            ("Menu", "Tool Item_i"),
        ] {
            let m = snap.menus.iter().find(|m| m.title == title);
            let m = m.unwrap_or_else(|| panic!("no {title}: {:?}", titles(&snap.menus)));
            assert_eq!(render(&m.items), items, "{title}");
            let MenuOrigin::Menu { owner, menu } = &m.origin else {
                panic!("{title}: {:?}", m.origin)
            };
            assert_eq!(owner, menu, "{title}: the button lists the items");
            menus.push(m.clone());
        }
        assert!(!titles(&snap.menus).contains(&"ToolBtn".to_string()));
        let more = flatten(&menus[0].items)
            .into_iter()
            .find(|i| i.label == "More Classic")
            .unwrap()
            .clone();
        assert_eq!(
            c.click(&w, &more.id()).await,
            Err(Gtk3Error::NotAnItem(more.node.path.clone()))
        );
        assert_eq!(
            c.click(&w, &item_id(&tool_button)).await,
            Err(Gtk3Error::UnknownItem(tool_button.path.clone()))
        );
        for (label, line) in [
            ("Run Classic", "classic-run"),
            ("Deep Classic", "classic-deep"),
            ("Hand Item", "hand-item"),
            ("Tool Item", "tool-item"),
        ] {
            let item = flatten(
                &snap
                    .menus
                    .iter()
                    .flat_map(|m| m.items.clone())
                    .collect::<Vec<_>>(),
            )
            .into_iter()
            .find(|i| i.label == label)
            .unwrap()
            .clone();
            let done = c.click(&w, &item.id()).await.unwrap();
            assert!(!done.opened_submenu, "{label}");
            assert!(f.wait_line(line, 1), "{label}: {:?}", f.lines());
        }
    });
    // Each item ran once; the tool's own button never did.
    assert_eq!(
        f.lines(),
        [
            "ready",
            "classic-run",
            "classic-deep",
            "hand-item",
            "tool-item"
        ]
    );
    finish(h, &f);
}
