//! G1 against menu buttons outside the header bar and toolbars
//! (fixture_gtk3_menu.py with gtk3_menu_places.py, on broadwayd, private
//! buses): menu buttons in list rows, in content, in a sidebar and on a
//! stack page are never listed, entered or clicked (G1-11), while the
//! header bar's, the toolbar's and the menu bar's menus still are.
//! Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test gtk3_headless_places -- --ignored`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use atspi::gtk3::{flatten, item_id, Gtk3Error, Gtk3Menu, Gtk3MenuClient};
use atspi::{NodeRef, WindowInfo};
use atspi_support::{a11y, enabled, Display, Harness, APP_ID, TITLE};

/// The menus' items the fixture's places widgets hold.
const OUTSIDE: [&str; 6] = [
    "Remove Account 1",
    "Remove Account 2",
    "Forget Account 3",
    "Box Action",
    "Side Action",
    "Page Action",
];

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

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn menu_buttons_outside_bars_are_never_listed_entered_or_clicked() {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return;
    }
    let Some(mut h) = Harness::start(Display::Broadway) else {
        return;
    };
    let f = h.spawn_fixture("gtk3_menu");
    let nodes: Vec<_> = OUTSIDE.iter().map(|l| named(&h, f.pid, l)).collect();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let session = zbus::connection::Builder::address(h.session_address.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        let c = Gtk3MenuClient::new(session);
        let w = WindowInfo {
            window_id: 1,
            pid: f.pid,
            app_id: APP_ID.into(),
            title: TITLE.into(),
        };
        for pass in ["first read", "focus"] {
            let snap = match pass {
                "focus" => c.focus_in(&w).await.unwrap(),
                _ => c.menus(&w).await.unwrap(),
            };
            let stats = snap.read.clone().unwrap();
            let t = titles(&snap.menus);
            eprintln!("{pass}: {t:?} {stats:?}");
            // The header bar's, the toolbar's and the menu bar's menus.
            for want in ["Main Menu", "Tools", "Classic", "HandPopup", "Menu", "File"] {
                assert!(t.iter().any(|x| x == want), "{pass}: no {want} in {t:?}");
            }
            let labels = all_labels(&snap.menus);
            for l in OUTSIDE {
                assert!(!labels.iter().any(|x| x == l), "{pass}: {l} in {labels:?}");
            }
            for n in &nodes {
                assert_eq!(
                    c.click(&w, &item_id(n)).await,
                    Err(Gtk3Error::UnknownItem(n.path.clone())),
                    "{pass}: {n}"
                );
            }
            // Rows 3, box, sidebar, page; popovers: rows 2, box, sidebar.
            assert_eq!(
                (stats.buttons_outside_bars, stats.popovers_outside_bars),
                (6, 4),
                "{pass}"
            );
        }
    });
    // Nothing ran and nothing was shown.
    assert_eq!(f.lines(), ["ready"]);
    assert!(!a11y::status(&h.session(), "IsEnabled").unwrap());
    h.shutdown().unwrap();
}
