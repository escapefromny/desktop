use super::*;
use crate::fixtures::{self, ALL, now, stamped, zone};
use crate::testutil::Scratch;

fn candidate(path: PathBuf, product: Product) -> Candidate {
    Candidate {
        path,
        product,
        pid: 1,
        needs_server_line: false,
    }
}

fn rejections(result: Result<Candidate, Vec<(PathBuf, Rejection)>>) -> Vec<Rejection> {
    result.unwrap_err().into_iter().map(|(_, r)| r).collect()
}

#[test]
fn each_products_fresh_log_is_chosen() {
    let s = Scratch::new("select-each");
    for (i, f) in ALL.iter().enumerate() {
        let path = s.write(&format!("{i}.log"), f.server_start);
        let chosen = choose(&[candidate(path.clone(), f.product)], now(), &zone()).unwrap();
        assert_eq!(chosen.path, path, "{:?}", f.product);
    }
}

#[test]
fn the_most_recent_entry_wins_across_products() {
    let s = Scratch::new("select-recent");
    let older = s.write("barrier.log", &stamped("2026-11-26T11:00:00", "older"));
    let newer = s.write("deskflow.log", "[2026-11-26T11:45:00.001] INFO: newer\n");
    let mid = s.write("synergy.log", &stamped("2026-11-26T11:44:59", "mid"));
    let cands = [
        candidate(older, Product::Barrier),
        candidate(newer.clone(), Product::Deskflow),
        candidate(mid, Product::Synergy),
    ];
    assert_eq!(choose(&cands, now(), &zone()).unwrap().path, newer);
}

#[test]
fn file_age_does_not_matter_only_entries_do() {
    // The file written last holds the older entry.
    let s = Scratch::new("select-mtime");
    let newer = s.write("a.log", &stamped("2026-11-26T11:50:00", "newer"));
    let older = s.write("b.log", &stamped("2026-11-26T11:10:00", "older"));
    let cands = [
        candidate(older, Product::Barrier),
        candidate(newer.clone(), Product::Barrier),
    ];
    assert_eq!(choose(&cands, now(), &zone()).unwrap().path, newer);
}

#[test]
fn ties_go_to_the_earlier_candidate() {
    let s = Scratch::new("select-tie");
    let a = s.write("a.log", &stamped("2026-11-26T11:00:00", "a"));
    let b = s.write("b.log", &stamped("2026-11-26T11:00:00", "b"));
    let cands = [
        candidate(a.clone(), Product::Barrier),
        candidate(b, Product::Barrier),
    ];
    assert_eq!(choose(&cands, now(), &zone()).unwrap().path, a);
}

#[test]
fn stale_logs_are_ignored_even_when_they_are_the_newest_file() {
    let s = Scratch::new("select-stale");
    // 12:00 local now; 03:59:59 is 8 h 0 m 1 s ago.
    let stale = s.write("stale.log", &stamped("2026-11-26T03:59:59", "stale"));
    let fresh = s.write("fresh.log", &stamped("2026-11-26T04:00:00", "exactly 8 h"));
    let cands = [
        candidate(stale.clone(), Product::Synergy),
        candidate(fresh.clone(), Product::Synergy),
    ];
    assert_eq!(choose(&cands, now(), &zone()).unwrap().path, fresh);
    let only_stale = [candidate(stale, Product::Synergy)];
    assert_eq!(
        rejections(choose(&only_stale, now(), &zone())),
        [Rejection::Stale {
            age: Duration::from_secs(8 * 3600 + 1)
        }]
    );
}

#[test]
fn staleness_reads_local_stamps_in_the_injected_zone() {
    let s = Scratch::new("select-zone");
    let path = s.write("z.log", &stamped("2026-11-26T11:00:00", "x"));
    let cands = [candidate(path, Product::Barrier)];
    // In UTC that stamp is 9 hours before 20:00Z, so stale.
    assert!(choose(&cands, now(), &TimeZone::UTC).is_err());
    assert!(choose(&cands, now(), &zone()).is_ok());
}

#[test]
fn entries_from_the_future_are_fresh() {
    let s = Scratch::new("select-future");
    let path = s.write("f.log", &stamped("2026-11-27T09:00:00", "clock skew"));
    assert!(choose(&[candidate(path, Product::Barrier)], now(), &zone()).is_ok());
}

#[test]
fn the_newest_entry_is_the_last_stamped_line() {
    let s = Scratch::new("select-last");
    let text = format!(
        "{}{}\t/src/lib/server/Server.cpp:439\nstarted server (IPv4), waiting for clients\n",
        stamped("2026-11-25T20:00:00", "old"),
        stamped("2026-11-26T11:00:00", "fresh"),
    );
    let path = s.write("l.log", &text);
    assert!(choose(&[candidate(path, Product::Barrier)], now(), &zone()).is_ok());
}

#[test]
fn every_reason_a_log_is_passed_over() {
    let s = Scratch::new("select-reasons");
    let unstamped = s.write("plain.log", "started server (IPv4), waiting for clients\n");
    let empty = s.write("empty.log", "");
    let dir = s.join("dir.log");
    std::fs::create_dir_all(&dir).unwrap();
    let no_server = s.write("ns.log", fixtures::DESKFLOW_1_27.server_start);
    let cands = [
        candidate(s.join("missing.log"), Product::Deskflow),
        candidate(unstamped, Product::Barrier),
        candidate(empty, Product::Barrier),
        candidate(dir, Product::Barrier),
        Candidate {
            needs_server_line: true,
            ..candidate(no_server, Product::Deskflow)
        },
    ];
    let got = rejections(choose(&cands, now(), &zone()));
    assert_eq!(got[0], Rejection::Missing);
    assert_eq!(got[1], Rejection::NoTimestamp);
    assert_eq!(got[2], Rejection::NoTimestamp);
    assert!(matches!(got[3], Rejection::Unreadable(_)), "{:?}", got[3]);
    assert_eq!(got[4], Rejection::NotServer);
    assert_eq!(got.len(), 5);
}

#[test]
fn a_started_server_line_confirms_an_unknown_role() {
    let s = Scratch::new("select-started");
    let path = s.write("d.log", fixtures::DESKFLOW_1_24.server_start);
    let c = Candidate {
        needs_server_line: true,
        ..candidate(path.clone(), Product::Deskflow)
    };
    assert_eq!(choose(&[c], now(), &zone()).unwrap().path, path);
}

#[test]
fn no_candidates_is_an_empty_rejection_list() {
    assert_eq!(choose(&[], now(), &zone()).unwrap_err(), vec![]);
}
