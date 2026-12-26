//! The shipped tree's structure against the behavior inventory
//! (keys-defaults.md, Test plan; tools/inventory-tests/README.md,
//! Structure).
//!
//! `tests/inventory/structure/` holds every inventory section as a table
//! named by its section id, in its slot file and position, with the
//! section's Context as its `when` and one entry per row. Loaded over the
//! shipped tree, it replaces every shipped keymap and modmap file, so both
//! configs compile against the same settings and groups. Each shipped
//! table, found by the `# <section id>` comment that opens its block, must
//! then match its section's table: same file and order, the same compiled
//! `when`, the same combos (keymaps) or the same targets (modmaps). The
//! inventory cases only play each section's positive Test context, so
//! this is what catches a `when` that is too broad or a row that was added
//! or lost.

mod support;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use cabbie_config::{Config, Origin};
use support::{config, defaults_dir};

fn structure_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/inventory/structure")
}

fn expected() -> Config {
    cabbie_config::load(&[defaults_dir(), structure_dir()])
        .unwrap_or_else(|e| panic!("the structure tree does not load:\n{e}"))
}

fn toml_files(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".toml") && !n.starts_with('.'))
        .collect()
}

/// The section id a shipped table's block opens with: the first word of
/// the comment lines just above its header, without a trailing `:`. None
/// for a table with no comment above it, which continues the section of
/// the table before it (a section the shipped tree writes as several
/// tables; overrides.toml `[[structure]]`).
fn section_id(origin: &Origin) -> Option<String> {
    let text = fs::read_to_string(origin.path()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let mut first = origin.location().line - 1;
    while first > 0 && lines[first - 1].starts_with('#') {
        first -= 1;
    }
    let comment = lines[first].strip_prefix("# ");
    let word = comment.and_then(|c| c.split_whitespace().next());
    match word {
        Some(w) if first < origin.location().line - 1 => Some(w.trim_end_matches(':').to_owned()),
        _ => None,
    }
}

fn file_name(origin: &Origin) -> String {
    origin
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// A table's place, its compiled `when` and its entries, for comparison.
#[derive(Debug, PartialEq)]
struct Table {
    file: String,
    id: String,
    when: String,
    entries: String,
}

/// Every keymap, then every modmap, of `config`, in load order. `id`
/// names a table: by its comment in the shipped tree, by its name in the
/// structure tree. A table `id` gives no name continues the section of the
/// table before it in the same file.
fn tables(config: &Config, id: impl Fn(&Origin, &str) -> Option<String>) -> Vec<Table> {
    // An empty keymap decides nothing: it is a placeholder that holds its
    // file's place in the order (keys-defaults.md, Ordering:
    // 20-user-hardware.toml), and the inventory has no section for it.
    let keymaps = config.keymaps().iter().filter(|k| !k.is_empty()).map(|k| {
        let combos: Vec<String> = k.entries().map(|(c, _)| c.to_string()).collect();
        (
            k.origin(),
            k.name(),
            format!("{:?}", k.when()),
            combos.join(" "),
        )
    });
    let modmaps = config.modmaps().iter().map(|m| {
        let kind = format!("{:?}", m.kind());
        (m.origin(), m.name(), format!("{:?}", m.when()), kind)
    });
    let mut out: Vec<Table> = Vec::new();
    for (origin, name, when, entries) in keymaps.chain(modmaps) {
        let file = file_name(origin);
        let id = id(origin, name).unwrap_or_else(|| match out.last() {
            Some(prev) if prev.file == file => prev.id.clone(),
            _ => panic!("{origin}: no `# <section id>` comment above the table"),
        });
        out.push(Table {
            file,
            id,
            when,
            entries,
        });
    }
    out
}

#[test]
fn the_structure_tree_replaces_every_shipped_file() {
    for dir in ["keymaps", "modmaps"] {
        assert_eq!(
            toml_files(&structure_dir().join(dir)),
            toml_files(&defaults_dir().join(dir)),
            "{dir}/: regenerate (tools/inventory-tests/README.md), or the shipped tree has a file the inventory has no slot for"
        );
    }
}

#[test]
fn every_shipped_table_matches_its_inventory_section() {
    let shipped = tables(&config(), |origin, _| section_id(origin));
    let expected = tables(&expected(), |_, name| Some(name.to_owned()));
    let ids = |t: &[Table]| -> Vec<String> {
        t.iter().map(|t| format!("{}: {}", t.file, t.id)).collect()
    };
    let (have, want) = (ids(&shipped), ids(&expected));
    if have != want {
        let at = have.iter().zip(&want).take_while(|(h, w)| h == w).count();
        let near = |v: &[String]| v[at.saturating_sub(1)..(at + 2).min(v.len())].to_vec();
        panic!(
            "tables, by file and order, differ from the inventory's slots and positions at \
             table {at} ({} shipped, {} in the inventory):\n  shipped:   {:?}\n  inventory: {:?}",
            have.len(),
            want.len(),
            near(&have),
            near(&want)
        );
    }
    let mismatches: Vec<String> = shipped
        .iter()
        .zip(&expected)
        .filter(|(s, e)| s != e)
        .map(|(s, e)| {
            let mut why = Vec::new();
            if s.when != e.when {
                why.push(format!(
                    "  when\n    shipped:   {}\n    inventory: {}",
                    s.when, e.when
                ));
            }
            if s.entries != e.entries {
                why.push(format!(
                    "  entries\n    shipped:   {}\n    inventory: {}",
                    s.entries, e.entries
                ));
            }
            format!("{}: {}\n{}", s.file, s.id, why.join("\n"))
        })
        .collect();
    assert!(
        mismatches.is_empty(),
        "{} of {} tables differ from their inventory section:\n\n{}",
        mismatches.len(),
        shipped.len(),
        mismatches.join("\n\n")
    );
}

#[test]
fn every_section_has_a_table_in_the_structure_tree() {
    // The structure tree is not empty or stale: the shipped tree has more
    // than 150 sections in it (keys-defaults.md, Ordering), and every
    // structure table is named by a section id.
    let expected = tables(&expected(), |_, name| Some(name.to_owned()));
    assert!(expected.len() > 150, "{} tables", expected.len());
    assert!(
        expected.iter().all(|t| t.id.contains('.')),
        "{:?}",
        expected.first()
    );
}
