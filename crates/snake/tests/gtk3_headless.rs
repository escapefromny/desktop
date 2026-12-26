//! G1 against a real GTK3 app (fixture_gtk3_menu.py) on broadwayd, on
//! private session, system and a11y buses (tests/atspi_support).
//! Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test gtk3_headless -- --ignored`.
//!
//! The fixture's actions only append lines to its output file; every
//! popover and GtkMenu logs "shown <name>" if it is ever shown, and the
//! tests assert it never is.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use atspi::gtk3::{flatten, Gtk3Error, Gtk3Item, Gtk3Menu, Gtk3MenuClient, ItemKind};
use atspi::WindowInfo;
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

fn item<'a>(menus: &'a [Gtk3Menu], label: &str) -> &'a Gtk3Item {
    menus
        .iter()
        .flat_map(|m| flatten(&m.items))
        .find(|i| i.label == label)
        .unwrap_or_else(|| panic!("no item {label:?}"))
}

fn menu<'a>(menus: &'a [Gtk3Menu], title: &str) -> &'a Gtk3Menu {
    menus
        .iter()
        .find(|m| m.title == title)
        .unwrap_or_else(|| panic!("no menu {title:?}"))
}

fn labels(items: &[Gtk3Item]) -> Vec<String> {
    items
        .iter()
        .map(|i| match &i.kind {
            ItemKind::Separator => "---".to_string(),
            ItemKind::Heading => format!("#{}", i.label),
            _ => format!(
                "{}{}{}",
                i.label,
                i.mnemonic.map(|m| format!("_{m}")).unwrap_or_default(),
                if i.enabled { "" } else { "-" }
            ),
        })
        .collect()
}

/// Ends a test: nothing was shown, a11y is still off, clean and isolated
/// teardown.
fn finish(h: Harness, f: &Fixture) {
    let shown: Vec<_> = f
        .lines()
        .into_iter()
        .filter(|l| l.starts_with("shown"))
        .collect();
    assert!(shown.is_empty(), "a popover or menu was shown: {shown:?}");
    assert!(!a11y::status(&h.session(), "IsEnabled").unwrap());
    // shutdown runs the isolation check too (A1-9).
    h.shutdown().unwrap();
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn reads_menus_without_opening_them() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        let snap = c.menus(&win(f.pid)).await.unwrap();
        let stats = snap.read.clone().unwrap();
        eprintln!("read: {stats:?}");
        let titles: Vec<_> = snap.menus.iter().map(|m| m.title.as_str()).collect();
        // Doc and Hdr are hand-built popovers whose pages do not link up
        // (gtk3_headless_shapes.rs). HandPopup, Classic and the tool
        // button's "Menu" are menu buttons' GtkMenus
        // (gtk3_headless_owners.rs).
        assert_eq!(
            titles,
            vec![
                "Tools",
                "Main Menu",
                "Prefs",
                "HandPopup",
                "Classic",
                "File",
                "Menu"
            ]
        );
        // RB2-1: which titles are a menu button's name, so may be GTK's
        // own "Menu": the app-set names and the label too, never a menu
        // bar's menu.
        let from_name: Vec<_> = snap.menus.iter().map(|m| (m.title.as_str(), m.title_from_name)).collect();
        assert_eq!(
            from_name,
            [
                ("Tools", true),
                ("Main Menu", true),
                ("Prefs", true),
                ("HandPopup", true),
                ("Classic", true),
                ("File", false),
                ("Menu", true)
            ]
        );
        assert_eq!(stats.popovers_ignored, 1, "Search is a widget popover");
        let main = menu(&snap.menus, "Main Menu");
        assert_eq!(
            labels(&main.items),
            [
                "Poke_p",
                "Gated Thing_g-",
                "Unlock Gated_u",
                "---",
                "#Display",
                "Show Grid_g",
                "Mode A_a",
                "Mode B_b",
                "---",
                "Zoom_z"
            ]
        );
        assert_eq!(main.items[5].kind, ItemKind::Check { checked: None });
        assert_eq!(main.items[6].kind, ItemKind::Radio { checked: None });
        let file = menu(&snap.menus, "File");
        assert_eq!(file.mnemonic, Some('f'));
        assert_eq!(
            labels(&file.items),
            ["New_n", "Open-", "---", "Show Toolbar_t", "Recent_r"]
        );
        // The accelerator from the item's key binding, in GTK syntax (X1).
        assert_eq!(file.items[0].accel.as_deref(), Some("<Primary>n"));
        assert_eq!(file.items[3].accel, None);
        assert_eq!(
            file.items[3].kind,
            ItemKind::Check {
                checked: Some(true)
            }
        );
        let ItemKind::Submenu(recent) = &file.items[4].kind else {
            panic!()
        };
        assert_eq!(labels(recent), ["Recent One_o"]);
        // The menu-open path: states only.
        let again = c.menus(&win(f.pid)).await.unwrap();
        assert!(again.read.is_none());
        eprintln!(
            "refresh: {} states in {:?}",
            again.states_read, again.elapsed
        );
        assert_eq!(again.menus, snap.menus);
    });
    finish(h, &f);
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn clicks_items_and_sees_live_state_with_popovers_never_shown() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        let snap = c.menus(&w).await.unwrap();
        let gated = item(&snap.menus, "Gated Thing").id();
        assert_eq!(
            c.click(&w, &gated).await.unwrap_err(),
            Gtk3Error::Disabled("Gated Thing".into())
        );
        let open = item(&snap.menus, "Open").id();
        assert!(matches!(
            c.click(&w, &open).await,
            Err(Gtk3Error::Disabled(_))
        ));
        c.click(&w, &item(&snap.menus, "Unlock Gated").id())
            .await
            .unwrap();
        assert!(f.wait_line("unlock", 1));
        let snap = c.menus(&w).await.unwrap();
        assert!(snap.read.is_none(), "live change seen by the state refresh");
        assert!(item(&snap.menus, "Gated Thing").enabled);
        for (label, line) in [
            ("Gated Thing", "gated"),
            ("Poke", "poke"),
            ("Show Grid", "grid true"),
            ("Mode B", "mode b"),
            ("Show Toolbar", "toolbar false"),
            ("New", "file-new"),
            ("Recent One", "recent-one"),
        ] {
            let done = c.click(&w, &item(&snap.menus, label).id()).await.unwrap();
            assert!(!done.opened_submenu, "{label}");
            eprintln!("clicked {label} in {:?}", done.elapsed);
            assert!(f.wait_line(line, 1), "{label}: {:?}", f.lines());
        }
        let snap = c.menus(&w).await.unwrap();
        assert_eq!(
            item(&snap.menus, "Show Toolbar").kind,
            ItemKind::Check {
                checked: Some(false)
            }
        );
        // Every action ran once; nothing else ran.
        let lines = f.lines();
        assert_eq!(lines.len(), 9, "{lines:?}");
    });
    finish(h, &f);
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn a_popover_submenu_is_learned_on_click_and_the_popover_restored() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        let snap = c.menus(&w).await.unwrap();
        let zoom = item(&snap.menus, "Zoom");
        assert_eq!(zoom.kind, ItemKind::Action, "openers look like items");
        let done = c.click(&w, &zoom.id()).await.unwrap();
        assert!(done.opened_submenu, "the click switched the popover page");
        let snap = c.menus(&w).await.unwrap();
        assert!(snap.read.is_none());
        let zoom = item(&snap.menus, "Zoom");
        let ItemKind::Submenu(kids) = &zoom.kind else {
            panic!("{zoom:?}")
        };
        assert_eq!(labels(kids), ["Zoom In_i", "Zoom Out_o"]);
        // The learned items run while their page is hidden.
        c.click(&w, &kids[0].id()).await.unwrap();
        assert!(f.wait_line("zoom-in", 1), "{:?}", f.lines());
        // The popover is back on its main page: a fresh read agrees.
        c.forget(w.pid, w.window_id).await;
        let fresh = c.menus(&w).await.unwrap();
        assert_eq!(fresh.read.as_ref().unwrap().popovers_navigated, 0);
        let main = menu(&fresh.menus, "Main Menu");
        assert_eq!(labels(&main.items).last().unwrap(), "Zoom_z");
        assert_eq!(f.lines().len(), 2, "{:?}", f.lines());
    });
    finish(h, &f);
}
