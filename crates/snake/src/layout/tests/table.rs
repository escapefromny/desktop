//! The table itself agrees with the frame's role and key tables.

use crate::frame::keys::{action_key, normalize_label};
use crate::frame::roles::action_role;
use crate::layout::accel::canonical;
use crate::layout::table::{denied, last_segment, matches, TABLE};

fn bare(pattern: &str) -> &str {
    pattern.strip_prefix("*.").unwrap_or(pattern)
}

#[test]
fn every_pattern_votes_for_its_own_role_or_none() {
    // The frame finds a source menu's role from its actions first; a
    // pattern that voted elsewhere could move a whole L1 menu.
    for e in TABLE {
        for p in e.actions {
            let vote = action_role(p);
            assert!(vote.is_none() || vote == Some(e.role), "{p} votes {vote:?}, placed in {:?}", e.role);
        }
    }
}

#[test]
fn every_pattern_names_one_command_with_one_canonical_key() {
    for e in TABLE {
        assert!(!e.actions.is_empty(), "{}", e.label);
        let keys: Vec<_> = e.actions.iter().map(|p| action_key(bare(p))).collect();
        assert!(keys.windows(2).all(|w| w[0] == w[1]), "{}: {keys:?}", e.label);
        for p in e.actions {
            assert!(!denied(p), "{p} is denied");
            assert!(p.starts_with("*.") || p.contains('.'), "{p} has no scope");
            for other in TABLE.iter().filter(|o| o.label != e.label) {
                let sample = p.replace("*.", "win.");
                assert!(!other.names(&sample), "{sample} named by {} and {}", e.label, other.label);
            }
        }
    }
    let mut keys: Vec<_> = TABLE.iter().filter_map(|e| action_key(bare(e.actions[0]))).collect();
    let n = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), n, "two entries share a canonical key");
}

#[test]
fn labels_and_titles_are_unique_and_normalized() {
    let mut seen: Vec<String> = vec![];
    for e in TABLE {
        let mut own: Vec<String> = e.titles.iter().map(|t| t.to_string()).collect();
        assert!(own.iter().all(|t| normalize_label(t) == *t), "{}: titles not normalized", e.label);
        own.push(normalize_label(e.label));
        own.sort_unstable();
        own.dedup();
        for t in own {
            assert!(!seen.contains(&t), "{t} names two entries");
            seen.push(t);
        }
    }
}

#[test]
fn standard_accelerators_are_in_the_extensions_form() {
    for e in TABLE.iter().filter(|e| !e.accel.is_empty()) {
        assert_eq!(canonical(e.accel).as_deref(), Some(e.accel), "{}", e.label);
    }
}

#[test]
fn only_cut_and_copy_put_the_keystroke_first() {
    let first: Vec<_> = TABLE.iter().filter(|e| e.keys_first).map(|e| e.label).collect();
    assert_eq!(first, ["Cut", "Copy"]);
}

#[test]
fn patterns_match_by_last_segment_or_exactly() {
    assert!(matches("*.save", "page.save") && matches("*.save", "doc.save"));
    assert!(!matches("*.save", "save") && !matches("*.save", ".save-as"));
    assert!(!matches("*.save", "page.save-as") && !matches("*.save", "page.autosave"));
    // L1-6: one non-empty scope without dots.
    assert!(!matches("*.save", ".save") && !matches("*.save", "x.delete.save") && !matches("*.save", "a..save"));
    assert!(!matches("*.save", "page.") && !matches("*.save", "."));
    assert!(matches("page.move-left", "page.move-left") && !matches("page.move-left", "win.move-left"));
    assert_eq!(last_segment("a.b.c"), "c");
    assert_eq!(last_segment("plain"), "plain");
}
