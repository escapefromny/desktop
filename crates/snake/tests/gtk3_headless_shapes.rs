//! G1 against GTK3 widgets whose trees are not plain menus
//! (fixture_gtk3_menu.py on broadwayd, private buses): a combo box is never
//! a menu (G1-1); hand-built GtkPopoverMenus get their submenus through
//! GTK's back buttons, or are skipped, and are never navigated (G1-2).
//! Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test gtk3_headless_shapes -- --ignored`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use atspi::gtk3::{flatten, item_id, Gtk3Error, Gtk3Item, Gtk3Menu, Gtk3MenuClient, ItemKind};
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

fn all_labels(menus: &[Gtk3Menu]) -> Vec<String> {
    menus
        .iter()
        .flat_map(|m| flatten(&m.items))
        .map(|i| i.label.clone())
        .collect()
}

/// Every node named `label` under the fixture's frame, found with the
/// harness's own reads (not the code under test).
fn named(h: &Harness, pid: u32, label: &str) -> Vec<NodeRef> {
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
    out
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
fn a_combo_box_is_never_listed_or_clicked() {
    let Some((h, f)) = setup() else { return };
    let beta = named(&h, f.pid, "Beta");
    assert_eq!(beta.len(), 1, "the fixture's combo box choice");
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        let snap = c.menus(&w).await.unwrap();
        let titles: Vec<_> = snap.menus.iter().map(|m| m.title.as_str()).collect();
        assert!(!titles.contains(&"Alpha"), "{titles:?}");
        let labels = all_labels(&snap.menus);
        for l in ["Alpha", "Beta"] {
            assert!(!labels.iter().any(|x| x == l), "{l}: {labels:?}");
        }
        assert_eq!(
            c.click(&w, &item_id(&beta[0])).await,
            Err(Gtk3Error::UnknownItem(beta[0].path.clone()))
        );
        // A fresh read (focus) does not pick it up either.
        let snap = c.focus_in(&w).await.unwrap();
        assert!(!all_labels(&snap.menus).iter().any(|x| x == "Beta"));
        assert!(c.click(&w, &item_id(&beta[0])).await.is_err());
    });
    let lines = f.lines();
    assert!(!lines.iter().any(|l| l.starts_with("combo")), "{lines:?}");
    assert_eq!(lines, ["ready"]);
    finish(h, &f);
}

fn render(items: &[Gtk3Item]) -> String {
    items
        .iter()
        .map(|i| match &i.kind {
            ItemKind::Submenu(kids) => format!("{}({})", i.label, render(kids)),
            _ => i.label.clone(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn hand_built_popover_menus_are_linked_or_skipped_never_navigated() {
    let Some((h, f)) = setup() else { return };
    let foo = named(&h, f.pid, "Foo");
    let more = named(&h, f.pid, "More");
    assert_eq!((foo.len(), more.len()), (1, 1), "all pages are in the tree");
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        for pass in ["first read", "refresh", "focus"] {
            let snap = match pass {
                "focus" => c.focus_in(&w).await.unwrap(),
                _ => c.menus(&w).await.unwrap(),
            };
            if pass != "refresh" {
                assert_eq!(snap.read.as_ref().unwrap().popovers_unlinked, 2, "Doc, Hdr");
            }
            let titles: Vec<_> = snap.menus.iter().map(|m| m.title.as_str()).collect();
            assert!(
                !titles.contains(&"Doc") && !titles.contains(&"Hdr"),
                "{titles:?}"
            );
            let prefs = snap.menus.iter().find(|m| m.title == "Prefs").unwrap();
            assert_eq!(render(&prefs.items), "Reset Sort By(Name Date)", "{pass}");
            let labels = all_labels(&snap.menus);
            for l in [
                "Frob",
                "More",
                "Foo",
                "Bar",
                "Things",
                "Advanced",
                "Safe",
                "Danger Now",
                "Back",
            ] {
                assert!(!labels.iter().any(|x| x == l), "{pass}: {l} in {labels:?}");
            }
            let sort = flatten(&prefs.items)
                .into_iter()
                .find(|i| i.label == "Sort By")
                .unwrap()
                .clone();
            assert_eq!(
                c.click(&w, &sort.id()).await,
                Err(Gtk3Error::NotAnItem(sort.node.path.clone()))
            );
        }
        let snap = c.menus(&w).await.unwrap();
        let prefs = snap.menus.iter().find(|m| m.title == "Prefs").unwrap();
        let ItemKind::Submenu(kids) = &prefs.items[1].kind else {
            panic!("{prefs:?}")
        };
        for (i, line) in [(1, "date"), (0, "name")] {
            let done = c.click(&w, &kids[i].id()).await.unwrap();
            assert!(!done.opened_submenu);
            assert!(f.wait_line(line, 1), "{line}: {:?}", f.lines());
        }
        for n in [&foo[0], &more[0]] {
            assert_eq!(
                c.click(&w, &item_id(n)).await,
                Err(Gtk3Error::UnknownItem(n.path.clone()))
            );
        }
    });
    // Nothing navigated a popover, and only the two clicks ran.
    assert_eq!(f.lines(), ["ready", "date", "name"]);
    finish(h, &f);
}
