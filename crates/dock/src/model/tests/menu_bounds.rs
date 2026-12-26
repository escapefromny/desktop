//! A host's menu of any size: laid out in time linear in its entries, and
//! cut to `MAX_ENTRIES` before it is shown.
use std::time::{Duration, Instant};

use super::*;
use crate::log::sink::logged;
use crate::model::menu::{self, MAX_ENTRIES, Row};

fn item(label: &str) -> MenuEntry {
    MenuEntry::Item {
        label: label.into(),
        command: serde_json::Map::new(),
        checked: false,
        sensitive: true,
    }
}

fn sub(label: &str, items: Vec<MenuEntry>) -> MenuEntry {
    MenuEntry::Submenu {
        label: label.into(),
        items,
    }
}

/// The tallest menu by building each one it can open, as it is drawn.
fn tallest_by_rows(e: &[MenuEntry]) -> f64 {
    let open = (0..e.len()).map(|i| menu::height(&menu::rows(e, Some(i))));
    open.fold(menu::height(&menu::rows(e, None)), f64::max)
}

/// Every label of every menu it can open, the closed one's first.
fn labels_by_rows(e: &[MenuEntry]) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    let each = std::iter::once(None).chain((0..e.len()).map(Some));
    for (_, row) in each.flat_map(|open| menu::rows(e, open)) {
        if let Row::Item { label, .. } | Row::Title(label) | Row::Submenu { label, .. } = row
            && !all.contains(&label)
        {
            all.push(label);
        }
    }
    all
}

/// Numbers from a seed, the same every run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// A menu `depth` submenus deep at most, with repeated labels, labels the
/// same only once shown, and empty submenus.
fn made(rng: &mut Rng, depth: usize) -> Vec<MenuEntry> {
    let names = ["Open", "Quit", "Keep\n", "Keep ", "Options", ""];
    (0..rng.below(7))
        .map(|_| {
            let name = names[rng.below(names.len() as u64) as usize];
            match rng.below(5) {
                0 => MenuEntry::Separator,
                1 => MenuEntry::Title { label: name.into() },
                2 if depth > 0 => sub(name, made(rng, depth - 1)),
                _ => item(&format!("{name}{}", rng.below(3))),
            }
        })
        .collect()
}

#[test]
fn the_tallest_and_the_labels_are_those_of_the_rows_they_stand_for() {
    let mut rng = Rng(7);
    for i in 0..2000 {
        let e = made(&mut rng, 3);
        assert_eq!(menu::tallest(&e), tallest_by_rows(&e), "{i}: {e:?}");
        assert_eq!(menu::labels(&e), labels_by_rows(&e), "{i}: {e:?}");
    }
    assert_eq!(menu::tallest(&[]), 0.0);
    assert!(menu::labels(&[]).is_empty());
    // A submenu inside one counts its title and all it holds.
    let deep = vec![
        item("a"),
        sub("s", vec![sub("t", vec![item("x"), MenuEntry::Separator])]),
    ];
    let want = 2.0 * menu::ROW + 2.0 * menu::ROW + menu::RULE;
    assert_eq!(menu::tallest(&deep), want);
}

#[test]
fn a_menu_of_a_hundred_thousand_submenus_is_laid_out_at_once() {
    // Building every menu it can open takes hours for this one.
    let n = 100_000;
    let e: Vec<MenuEntry> = (0..n)
        .map(|i| sub(&format!("s{i}"), vec![item(&format!("i{i}")), item("same")]))
        .collect();
    let start = Instant::now();
    let tall = menu::tallest(&e);
    let labels = menu::labels(&e);
    let took = start.elapsed();
    assert_eq!(tall, (n + 2) as f64 * menu::ROW);
    assert_eq!(labels.len(), 2 * n + 1);
    assert!(took < Duration::from_secs(5), "{took:?}");
}

/// Entries in all, those inside submenus too.
fn count(e: &[MenuEntry]) -> usize {
    e.iter()
        .map(|e| match e {
            MenuEntry::Submenu { items, .. } => 1 + count(items),
            _ => 1,
        })
        .sum()
}

#[test]
fn a_menu_past_the_bound_keeps_its_first_entries_and_says_so_once() {
    let flat = |n: usize| -> Vec<MenuEntry> { (0..n).map(|i| item(&i.to_string())).collect() };
    let out = logged(|| assert_eq!(menu::kept(flat(MAX_ENTRIES)), flat(MAX_ENTRIES)));
    assert_eq!(out, "", "at the bound: all of it, nothing said");
    let out = logged(|| {
        assert_eq!(menu::kept(flat(MAX_ENTRIES + 1)), flat(MAX_ENTRIES));
        assert_eq!(menu::kept(flat(MAX_ENTRIES * 200)), flat(MAX_ENTRIES));
    });
    assert_eq!(
        out,
        format!(
            "efny-dock: a menu of {} entries: the dock shows the first {MAX_ENTRIES}\n",
            MAX_ENTRIES + 1
        )
    );
    // A submenu comes before what it holds, and counts as one.
    let nested = vec![item("first"), sub("s", flat(MAX_ENTRIES)), item("last")];
    let out = logged(|| {
        let kept = menu::kept(nested);
        assert_eq!(count(&kept), MAX_ENTRIES);
        assert_eq!(
            kept,
            vec![item("first"), sub("s", flat(MAX_ENTRIES - 2))],
            "the rest of the submenu and what follows it are cut"
        );
    });
    assert!(
        out.contains(&format!("a menu of {} entries", MAX_ENTRIES + 3)),
        "{out}"
    );
}

#[test]
fn a_huge_menu_opens_cut_to_the_bound() {
    let mut d = dock(vec![app("a", AppState::Running)]);
    d.right_press(at(&d, 0), Popup::None);
    let entries = (0..100_000)
        .map(|i| sub(&format!("s{i}"), vec![item("x")]))
        .collect();
    let effects = d.hear(
        Event::Host(HostMessage::Menu {
            key: "a".into(),
            entries,
        }),
        0.0,
    );
    let Some(Effect::OpenMenu { entries, .. }) = effects.first() else {
        panic!("{effects:?}")
    };
    assert_eq!(count(entries), MAX_ENTRIES);
    assert_eq!(entries.len(), MAX_ENTRIES / 2);
}
