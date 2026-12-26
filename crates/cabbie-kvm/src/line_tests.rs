use super::*;

fn utc(line: &str) -> Option<Timestamp> {
    timestamp(line)?.to_timestamp(&TimeZone::UTC)
}

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

#[test]
fn leaving_and_entering_in_every_product_form() {
    let cases = [
        // Barrier, Input Leap, Synergy 1 and Deskflow before 1.27.
        (
            "[2026-11-26T09:15:02] INFO: leaving screen",
            Some(Transition::Leave),
        ),
        (
            "[2026-11-26T09:15:02] INFO: entering screen",
            Some(Transition::Enter),
        ),
        // Deskflow 1.25 and 1.26.
        (
            "[2026-11-26T09:15:02.481] INFO: leaving screen",
            Some(Transition::Leave),
        ),
        // Deskflow 1.27 and later.
        (
            "[2026-11-26T09:15:02.481] INFO: leaving computer",
            Some(Transition::Leave),
        ),
        (
            "[2026-11-26T09:15:02.481] INFO: entering computer",
            Some(Transition::Enter),
        ),
        (
            "[2026-11-26T09:15:02] INFO: switch from \"a\" to \"b\" at 1,2",
            None,
        ),
        ("", None),
    ];
    for (line, want) in cases {
        assert_eq!(transition(line), want, "{line}");
    }
}

#[test]
fn matching_is_case_insensitive() {
    assert_eq!(transition("LEAVING SCREEN"), Some(Transition::Leave));
    assert_eq!(transition("Entering Screen"), Some(Transition::Enter));
    assert_eq!(transition("Leaving Computer"), Some(Transition::Leave));
}

#[test]
fn the_later_phrase_wins_on_a_mixed_line() {
    assert_eq!(
        transition("leaving screen, entering screen"),
        Some(Transition::Enter)
    );
    assert_eq!(
        transition("entering screen then leaving computer"),
        Some(Transition::Leave)
    );
}

#[test]
fn started_server_in_each_form() {
    assert!(started_server("started server (IPv4), waiting for clients"));
    assert!(started_server(
        "[2026-11-26T09:00:00] NOTE: started server, waiting for clients"
    ));
    assert!(started_server(
        "[2026-11-26T09:00:00.000] IPC: Started Server, waiting"
    ));
    assert!(!started_server(
        "[2026-11-26T09:00:00] NOTE: started client"
    ));
    assert!(!started_server("starting server"));
}

#[test]
fn second_precision_timestamps() {
    assert_eq!(
        utc("[2026-11-26T09:15:02] INFO: x"),
        Some(ts("2026-11-26T09:15:02Z"))
    );
}

#[test]
fn millisecond_and_longer_fractions() {
    assert_eq!(
        utc("[2026-11-26T09:15:02.481] INFO: x"),
        Some(ts("2026-11-26T09:15:02.481Z"))
    );
    assert_eq!(
        utc("[2026-11-26T09:15:02.5]"),
        Some(ts("2026-11-26T09:15:02.5Z"))
    );
    assert_eq!(
        utc("[2026-11-26T09:15:02.123456789] x"),
        Some(ts("2026-11-26T09:15:02.123456789Z"))
    );
}

#[test]
fn explicit_offsets_override_the_local_zone() {
    let la = TimeZone::fixed(Offset::from_hours(-8).unwrap());
    let at = |line: &str| timestamp(line).unwrap().to_timestamp(&la);
    assert_eq!(
        at("[2026-11-26T09:15:02Z] x"),
        Some(ts("2026-11-26T09:15:02Z"))
    );
    assert_eq!(
        at("[2026-11-26T09:15:02+02:00] x"),
        Some(ts("2026-11-26T07:15:02Z"))
    );
    assert_eq!(
        at("[2026-11-26T09:15:02.250-0130] x"),
        Some(ts("2026-11-26T10:45:02.25Z"))
    );
    assert_eq!(
        at("[2026-11-26T09:15:02] x"),
        Some(ts("2026-11-26T17:15:02Z"))
    );
}

#[test]
fn malformed_timestamps_are_rejected() {
    for line in [
        "2026-11-26T09:15:02 INFO: no bracket",
        "[2026-11-26T09:15:02 INFO: unclosed",
        "[2026-11-26 09:15:02] space separator",
        "[2026-11-26T09:15] too short",
        "[2026-13-01T00:00:00] bad month",
        "[2026-02-30T00:00:00] bad day",
        "[2026-11-26T24:00:00] bad hour",
        "[2026-11-26T09:60:00] bad minute",
        "[2026-11-26T09:15:02.] empty fraction",
        "[2026-11-26T09:15:02.1234567890] too long a fraction",
        "[2026-11-26T09:15:02+2] short offset",
        "[2026-11-26T09:15:02+24:00] offset hour",
        "[2026-11-26T09:15:02+01:60] offset minute",
        "[2026-11-26T09:15:02 junk]",
        "[2026-11-26T09:15:02ZZ]",
        "[20x6-11-26T09:15:02]",
        "[+026-11-26T09:15:02]",
        "\t/src/lib/deskflow/Computer.cpp:162",
        "started server (IPv4), waiting for clients",
        "",
    ] {
        assert_eq!(timestamp(line), None, "{line}");
    }
}
