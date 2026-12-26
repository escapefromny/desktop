use super::*;

fn win(window_id: u32, title: &str) -> WindowInfo {
    WindowInfo {
        window_id,
        pid: 7,
        app_id: "org.example.App".into(),
        title: title.into(),
    }
}

fn kept() -> Kept {
    Kept {
        menus: None,
        actions: Some(["page.begin-search".to_string()].into()),
    }
}

fn other() -> Kept {
    Kept {
        menus: Some(vec![]),
        actions: None,
    }
}

/// The installed context: focus `generation` of `window`, its reads those
/// of focus `origin`.
fn ctx(generation: u64, origin: u64, window: WindowInfo) -> FrameContext {
    FrameContext {
        generation,
        origin,
        window,
        ..FrameContext::default()
    }
}

/// A `LateReads` with `kept` landed for focus 4 of window 1 "Doc", and
/// its refetch asked for.
fn armed(kept: Kept) -> LateReads {
    let mut l = LateReads::default();
    l.landed(4, &win(1, "Doc"), kept);
    assert!(l.arm(4, &win(1, "Doc")));
    l
}

#[test]
fn the_refetch_snake_asked_for_is_served_once_from_the_reads() {
    let mut l = armed(kept());
    assert!(l.is_due(4, &win(1, "Doc")));
    assert_eq!(
        l.take_for(5, &win(1, "Doc"), &ctx(4, 4, win(1, "Doc"))),
        Some((4, Some(kept())))
    );
    assert!(!l.is_due(4, &win(1, "Doc")));
    // The next FocusChanged of the window reads again.
    assert_eq!(
        l.take_for(6, &win(1, "Doc"), &ctx(5, 4, win(1, "Doc"))),
        None,
        "served twice"
    );
}

#[test]
fn reads_that_landed_without_an_update_serve_a_later_refetch() {
    // The reads kept the frame (no MenusChanged): nothing is due, and a
    // FocusChanged of the window then is not served.
    let mut l = LateReads::default();
    l.landed(4, &win(1, "Doc"), kept());
    assert!(!l.is_due(4, &win(1, "Doc")));
    assert_eq!(
        l.take_for(5, &win(1, "Doc"), &ctx(4, 4, win(1, "Doc"))),
        None
    );
    // A late harvest then asks for a refetch: it gets those reads.
    let mut l = LateReads::default();
    l.landed(4, &win(1, "Doc"), kept());
    assert!(l.arm(4, &win(1, "Doc")));
    assert_eq!(
        l.take_for(5, &win(1, "Doc"), &ctx(4, 4, win(1, "Doc"))),
        Some((4, Some(kept())))
    );
}

#[test]
fn a_refetch_asked_for_before_the_reads_landed_reads_nothing() {
    // A late harvest's MenusChanged while the reads still run: the refetch
    // is the same focus, with no reads yet, and starts none.
    let mut l = LateReads::default();
    assert!(l.arm(4, &win(1, "Doc")));
    assert_eq!(
        l.take_for(5, &win(1, "Doc"), &ctx(4, 4, win(1, "Doc"))),
        Some((4, None))
    );
    // They land for the refetch's context (origin 4) and may update it.
    l.landed(4, &win(1, "Doc"), kept());
    assert!(l.arm(4, &win(1, "Doc")));
    assert_eq!(
        l.take_for(6, &win(1, "Doc"), &ctx(5, 4, win(1, "Doc"))),
        Some((4, Some(kept())))
    );
}

#[test]
fn the_refetch_of_a_refetch_is_the_same_focus() {
    // Focus 4's first update was refetched (5, origin 4); the background
    // walk's update is kept for focus 4 and serves the next refetch.
    let mut l = armed(kept());
    l.take_for(5, &win(1, "Doc"), &ctx(4, 4, win(1, "Doc")))
        .unwrap();
    l.landed(4, &win(1, "Doc"), other());
    assert!(l.arm(4, &win(1, "Doc")));
    assert_eq!(
        l.take_for(6, &win(1, "Doc"), &ctx(5, 4, win(1, "Doc"))),
        Some((4, Some(other())))
    );
    // Even when the refetch comes after later FocusChanged calls were
    // started and refused (not installed): the installed one decides.
    let mut l = armed(kept());
    assert_eq!(
        l.take_for(9, &win(1, "Doc"), &ctx(5, 4, win(1, "Doc"))),
        Some((4, Some(kept())))
    );
}

#[test]
fn what_is_kept_is_dropped_by_any_other_focus() {
    let cases = [
        // Another window, or the same one with another title.
        (5, win(2, "Doc"), ctx(4, 4, win(1, "Doc"))),
        (5, win(1, "Other"), ctx(4, 4, win(1, "Doc"))),
        // Another focus was installed in between (another window, or a
        // new focus of this one, whose reads are its own).
        (6, win(1, "Doc"), ctx(5, 5, win(2, "Doc"))),
        (6, win(1, "Doc"), ctx(5, 5, win(1, "Doc"))),
        // Not later than what is installed.
        (4, win(1, "Doc"), ctx(4, 4, win(1, "Doc"))),
        (3, win(1, "Doc"), ctx(4, 4, win(1, "Doc"))),
    ];
    for (generation, window, current) in cases {
        let mut l = armed(kept());
        assert_eq!(
            l.take_for(generation, &window, &current),
            None,
            "{generation} {window:?} {current:?}"
        );
        assert!(!l.is_due(4, &win(1, "Doc")));
        assert_eq!(
            l.take_for(5, &win(1, "Doc"), &ctx(4, 4, win(1, "Doc"))),
            None,
            "not dropped by {generation} {window:?}"
        );
    }
}

#[test]
fn newer_reads_of_the_same_focus_replace_the_due_ones_with_no_second_request() {
    let mut l = armed(kept());
    l.landed(4, &win(1, "Doc"), other());
    assert!(!l.arm(4, &win(1, "Doc")), "the refetch was still due");
    assert_eq!(
        l.take_for(5, &win(1, "Doc"), &ctx(4, 4, win(1, "Doc"))),
        Some((4, Some(other())))
    );
    // Another focus's reads start an entry of their own.
    let mut l = armed(kept());
    l.landed(6, &win(1, "Doc"), other());
    assert!(!l.is_due(4, &win(1, "Doc")) && !l.is_due(6, &win(1, "Doc")));
    assert!(l.arm(6, &win(1, "Doc")));
    let mut l = armed(kept());
    assert!(l.arm(4, &win(2, "Doc")), "another window");
    assert!(!l.is_due(4, &win(1, "Doc")));
}

#[test]
fn an_update_is_current_only_for_its_own_focus_and_its_refetches() {
    let w = win(1, "Doc");
    assert!(same_focus(4, &ctx(4, 4, w.clone()), 4, &w));
    assert!(same_focus(5, &ctx(5, 4, w.clone()), 4, &w), "its refetch");
    assert!(
        !same_focus(5, &ctx(4, 4, w.clone()), 4, &w),
        "a later focus is in flight"
    );
    assert!(
        !same_focus(5, &ctx(5, 5, w.clone()), 4, &w),
        "a new focus of the window"
    );
    assert!(
        !same_focus(5, &ctx(5, 4, win(2, "Doc")), 4, &w),
        "another window"
    );
    assert!(
        !same_focus(5, &ctx(5, 4, win(1, "Renamed")), 4, &w),
        "another title"
    );
}

#[test]
fn a_late_result_counts_only_for_its_own_focus_on_its_step() {
    let ctx = |generation, step| FrameContext {
        generation,
        step,
        ..FrameContext::default()
    };
    assert!(current_on(4, &ctx(4, Step::Standard), 4, Step::Standard));
    assert!(current_on(4, &ctx(4, Step::Harvest), 4, Step::Harvest));
    assert!(
        !current_on(5, &ctx(4, Step::Standard), 4, Step::Standard),
        "a later focus started"
    );
    assert!(
        !current_on(5, &ctx(5, Step::Standard), 4, Step::Standard),
        "a later focus is installed"
    );
    assert!(
        !current_on(4, &ctx(3, Step::Standard), 4, Step::Standard),
        "not installed"
    );
    assert!(
        !current_on(4, &ctx(4, Step::Harvest), 4, Step::Standard),
        "another step"
    );
}
