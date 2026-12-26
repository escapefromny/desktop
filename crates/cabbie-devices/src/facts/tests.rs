use super::*;

#[test]
fn bits_set_and_query() {
    let mut b = Bits::<2>::default();
    assert!(b.is_empty());
    b.set(0);
    b.set(63);
    b.set(64);
    b.set(127);
    b.set(128); // past capacity: ignored
    assert!(b.has(0) && b.has(63) && b.has(64) && b.has(127));
    assert!(!b.has(1) && !b.has(128) && !b.has(u16::MAX));
    assert_eq!(b.iter().collect::<Vec<_>>(), [0, 63, 64, 127]);
    b.clear(63);
    b.clear(64);
    b.clear(500); // past capacity: ignored
    assert_eq!(b.iter().collect::<Vec<_>>(), [0, 127]);
    assert_eq!(Bits::<2>::CAPACITY, 128);
    assert_eq!(Bits::<2>::of(&[5, 200]).iter().collect::<Vec<_>>(), [5]);
}

#[test]
fn sysfs_bitmaps_are_most_significant_word_first() {
    // A typical keyboard's `ev`: SYN, KEY, MSC, LED, REP.
    let ev = Bits::<1>::parse_sysfs("120013\n").unwrap();
    assert_eq!(ev.iter().collect::<Vec<_>>(), [0, 1, 4, 17, 20]);
    let key = Bits::<12>::parse_sysfs("1 0 10000000").unwrap();
    assert_eq!(key.iter().collect::<Vec<_>>(), [28, 128]);
    assert!(Bits::<1>::parse_sysfs("0").unwrap().is_empty());
}

#[test]
fn sysfs_bitmap_words_past_capacity_are_dropped() {
    let b = Bits::<1>::parse_sysfs("ffff 2").unwrap();
    assert_eq!(b.iter().collect::<Vec<_>>(), [1]);
}

#[test]
fn malformed_sysfs_bitmaps_are_rejected() {
    for bad in ["", " \n", "xyz", "1 g", "-1", "10000000000000000"] {
        assert_eq!(Bits::<2>::parse_sysfs(bad), None, "{bad:?}");
    }
}

fn keys(codes: &[u16]) -> Caps {
    Caps {
        ev: Bits::of(&[EV_KEY]),
        key: Bits::of(codes),
        ..Caps::default()
    }
}

fn full_keyboard() -> Vec<u16> {
    let mut k = LETTER_KEYS.to_vec();
    k.push(KEY_ENTER);
    k
}

#[test]
fn a_keyboard_has_every_letter_and_enter() {
    assert!(keys(&full_keyboard()).is_keyboard());
    let mut no_enter = LETTER_KEYS.to_vec();
    no_enter.push(1);
    assert!(!keys(&no_enter).is_keyboard());
    for missing in LETTER_KEYS {
        let k: Vec<u16> = full_keyboard()
            .into_iter()
            .filter(|&c| c != missing)
            .collect();
        assert!(!keys(&k).is_keyboard(), "without {missing}");
    }
}

#[test]
fn keys_without_ev_key_are_not_a_keyboard() {
    let caps = Caps {
        key: Bits::of(&full_keyboard()),
        ..Caps::default()
    };
    assert!(!caps.is_keyboard());
}

#[test]
fn rel_needs_the_event_type_and_an_axis() {
    let mut caps = Caps {
        ev: Bits::of(&[EV_REL]),
        ..Caps::default()
    };
    assert!(!caps.has_rel());
    caps.rel.set(0);
    assert!(caps.has_rel());
    caps.ev = Bits::default();
    assert!(!caps.has_rel());
}

#[test]
fn touch_axes() {
    let mt = Caps {
        ev: Bits::of(&[EV_ABS]),
        abs: Bits::of(&[ABS_MT_POSITION_X]),
        ..Caps::default()
    };
    assert!(mt.has_touch());
    let single = Caps {
        ev: Bits::of(&[EV_ABS, EV_KEY]),
        abs: Bits::of(&[ABS_X]),
        key: Bits::of(&[BTN_TOUCH]),
        ..Caps::default()
    };
    assert!(single.has_touch());
    // A joystick: ABS_X with no touch button.
    let stick = Caps {
        ev: Bits::of(&[EV_ABS]),
        abs: Bits::of(&[ABS_X]),
        ..Caps::default()
    };
    assert!(!stick.has_touch());
    let no_ev = Caps {
        abs: Bits::of(&[ABS_MT_POSITION_X]),
        ..Caps::default()
    };
    assert!(!no_ev.has_touch());
}
