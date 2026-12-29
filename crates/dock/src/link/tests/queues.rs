//! The bounded queues: the inbox, the page thread and the outbox.
use super::*;

#[test]
fn a_stalled_ui_stops_the_reader_at_the_inbox_bound() {
    let line = "{\"type\":\"ping\",\"id\":1}\n";
    let (tx, rx) = inbox();
    let taken = Arc::new(AtomicUsize::new(0));
    let stdin = Counted {
        inner: Cursor::new(line.repeat(200).into_bytes()),
        taken: taken.clone(),
    };
    spawn(LineReader::new(stdin), tx).unwrap();
    let lines = || taken.load(Ordering::SeqCst) / line.len();
    // The inbox holds INBOX_LEN and the reader one more, waiting to put it in.
    wait_until("a full inbox", || {
        rx.len() == INBOX_LEN && lines() == INBOX_LEN + 1
    });
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(
        (rx.len(), lines()),
        (INBOX_LEN, INBOX_LEN + 1),
        "it waits, it does not read on"
    );
    let _ = next(&rx);
    wait_until("one more line", || lines() == INBOX_LEN + 2);
    let mut n = 1;
    while !matches!(next(&rx), Event::End) {
        n += 1;
    }
    assert_eq!(n, 200, "nothing lost while it waited");
}

#[test]
fn pages_come_made_and_are_made_again_at_a_new_scale() {
    let page = |key: &str, n: usize| {
        let items: Vec<String> = (0..n)
            .map(|i| format!("{{\"id\":\"file:///d/{i}\",\"label\":\"{i}\",\"icon\":\"\",\"does\":\"open\",\"fit\":false}}"))
            .collect();
        format!(
            "{{\"key\":\"{key}\",\"title\":\"D\",\"uri\":\"file:///d\",\"kind\":\"folder\",\"usable\":true,\"note\":null,\"total\":{n},\"items\":[{}]}}",
            items.join(",")
        )
    };
    let stack = |key: &str, n| {
        format!(
            "{{\"type\":\"stack\",\"view\":\"grid\",\"display\":\"folder\",\"page\":{}}}\n",
            page(key, n)
        )
    };
    let screen = |scale: f64| {
        format!(
            "{{\"type\":\"screen\",\"width\":800,\"height\":600,\"scale\":{scale},\"work\":[0,0,800,600]}}\n"
        )
    };
    let text = [
        stack("a", 3),
        stack("b", 1),
        "{\"type\":\"tiles\",\"tiles\":[{\"kind\":\"stack\",\"key\":\"a\",\"name\":\"A\",\"face\":{\"kind\":\"pile\",\"layers\":[],\"dimmed\":false},\"drag\":\"stack\"}]}\n".into(),
        screen(2.0),
        format!("{{\"type\":\"subfolder\",\"page\":{}}}\n", page("a", 2)),
    ]
    .concat();
    let events = read_until(&text, |events| {
        events
            .iter()
            .any(|e| matches!(e, Event::Subfolder(p) if p.scale == 2.0))
            && events
                .iter()
                .any(|e| matches!(e, Event::Stack(p) if p.scale == 2.0))
    });
    let pages: Vec<(String, usize, f64, bool)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Stack(p) => Some((p.key.clone(), p.items.len(), p.scale, false)),
            Event::Subfolder(p) => Some((p.key.clone(), p.items.len(), p.scale, true)),
            _ => None,
        })
        .collect();
    let made_at_2: Vec<_> = pages.iter().filter(|p| p.2 == 2.0).collect();
    assert!(made_at_2.iter().any(|p| p.0 == "a" && !p.3), "{pages:?}");
    assert!(
        !made_at_2.iter().any(|p| p.0 == "b"),
        "b is no tile: not kept: {pages:?}"
    );
    assert!(
        pages
            .iter()
            .any(|p| p.0 == "a" && p.3 && p.2 == 2.0 && p.1 == 2),
        "{pages:?}"
    );
    let tiles_scales: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, Event::Tiles(_)))
        .collect();
    assert_eq!(
        tiles_scales.len(),
        2,
        "the tiles are drawn again at the new scale"
    );
}

#[test]
fn a_host_that_does_not_read_costs_messages_not_a_blocked_ui() {
    within("an outbox with a host that does not read", move || {
        let (started_tx, started) = mpsc::channel();
        let (go, go_rx) = mpsc::channel();
        let out = Arc::new(Mutex::new(Vec::new()));
        let gate = Gate {
            started: started_tx,
            go: Arc::new(Mutex::new(go_rx)),
            out: out.clone(),
        };
        let (outbox, writer) = Outbox::start(gate, OUTBOX_LEN);
        outbox.send(&ProgramMessage::Pong { id: 0 });
        started.recv_timeout(DEADLINE).unwrap();
        // The writer holds pong 0; the queue takes OUTBOX_LEN more; the rest go.
        for id in 1..=(OUTBOX_LEN as u32 + 10) {
            outbox.send(&ProgramMessage::Pong { id });
        }
        assert_eq!(outbox.dropped(), 10);
        drop(outbox);
        std::thread::spawn(move || while go.send(()).is_ok() {});
        writer.unwrap().join().unwrap();
        let text = String::from_utf8(out.lock().unwrap().clone()).unwrap();
        let ids: Vec<u32> = text
            .lines()
            .filter_map(|l| match decode_host_free(l) {
                Some(ProgramMessage::Pong { id }) => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, (0..=OUTBOX_LEN as u32).collect::<Vec<_>>());
    });
}

fn decode_host_free(line: &str) -> Option<ProgramMessage> {
    crate::protocol::decode_program(line.as_bytes()).ok()
}

#[test]
fn a_closed_stdout_stops_the_writer_and_nothing_else() {
    within("an outbox with a closed stdout", move || {
        let (outbox, writer) = Outbox::start(Broken, 4);
        outbox.send(&ProgramMessage::ShowApps);
        writer.unwrap().join().unwrap();
        for _ in 0..100 {
            outbox.send(&ProgramMessage::ShowApps);
        }
        assert_eq!(outbox.dropped(), 0, "a gone writer is not a full queue");
    });
}

#[test]
fn rejections_log_the_first_of_each_class_and_count_the_rest() {
    let mut r = Rejections::default();
    let bad = |line: &[u8]| decode_host(line).unwrap_err();
    let long = format!("{{\"x\":\"{}\",\"type\":1}}", "a".repeat(500));
    let first = r.reject(&bad(long.as_bytes()), long.as_bytes()).unwrap();
    assert!(
        first.contains("no-type") && first.ends_with('…') && first.len() < 400,
        "{first}"
    );
    assert!(r.reject(&bad(b"{}"), b"{}").is_none());
    assert!(r.reject(&bad(b"[]"), b"[]").is_some(), "another class");
    for _ in 0..7 {
        r.reject(&bad(b"{}"), b"{}");
    }
    let tenth = r.reject(&bad(b"{}"), b"{}").unwrap();
    assert!(tenth.contains("10 so far"), "{tenth}");
    assert_eq!(
        (
            r.count(Reject::NoType),
            r.count(Reject::NotObject),
            r.count(Reject::BadJson)
        ),
        (10, 1, 0)
    );
    assert!(r.untimely("hello").is_some() && r.untimely("hello").is_none());
    let e: DecodeError = bad(b"\xff");
    assert!(r.reject(&e, b"\xff").unwrap().contains("not-utf8"));
    let _ = HostMessage::Close;
}
