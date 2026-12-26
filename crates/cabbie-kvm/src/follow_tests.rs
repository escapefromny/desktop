use std::fs::OpenOptions;
use std::io::Write;

use super::*;
use crate::testutil::Scratch;

fn append(path: &Path, text: &str) {
    let mut f = OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap();
    f.write_all(text.as_bytes()).unwrap();
}

fn tail_of(text: &str, max: u64) -> (Vec<String>, u64) {
    let s = Scratch::new("tail");
    let path = s.write("t.log", text);
    let mut f = File::open(&path).unwrap();
    read_tail(&mut f, text.len() as u64, max).unwrap()
}

#[test]
fn tail_of_a_small_file_is_every_complete_line() {
    assert_eq!(tail_of("a\nb\n", 1024), (vec!["a".into(), "b".into()], 4));
}

#[test]
fn tail_leaves_out_an_unfinished_last_line() {
    assert_eq!(
        tail_of("a\nb\npart", 1024),
        (vec!["a".into(), "b".into()], 4)
    );
}

#[test]
fn tail_leaves_out_a_line_cut_by_the_window() {
    // The window "ne\nlast\n" starts inside "line".
    assert_eq!(tail_of("first\nline\nlast\n", 8), (vec!["last".into()], 16));
}

#[test]
fn tail_window_starting_on_a_line_boundary_still_drops_the_first_segment() {
    // The window is "last\n": its start cannot be known to be a line start.
    assert_eq!(tail_of("first\nlast\n", 5), (vec![], 11));
}

#[test]
fn tail_of_empty_and_newline_free_files() {
    assert_eq!(tail_of("", 1024), (vec![], 0));
    assert_eq!(tail_of("no newline", 1024), (vec![], 0));
    assert_eq!(tail_of("\n", 1024), (vec![], 1));
}

#[test]
fn tail_strips_carriage_returns_and_replaces_bad_utf8() {
    let s = Scratch::new("tail-bytes");
    let path = s.join("t.log");
    fs::write(&path, b"a\r\n\xffb\n").unwrap();
    let mut f = File::open(&path).unwrap();
    let (lines, _) = read_tail(&mut f, 6, 1024).unwrap();
    assert_eq!(lines, ["a", "\u{fffd}b"]);
}

#[test]
fn attach_returns_the_tail_and_follows_only_new_lines() {
    let s = Scratch::new("follow-new");
    let path = s.write("d.log", "old 1\nold 2\n");
    let (mut f, tail) = Follower::attach(&path).unwrap();
    assert_eq!(tail, ["old 1", "old 2"]);
    assert_eq!(f.path(), path);
    assert!(f.poll().unwrap().is_empty());
    append(&path, "new 1\nnew 2\n");
    assert_eq!(f.poll().unwrap(), ["new 1", "new 2"]);
    assert!(f.poll().unwrap().is_empty());
}

#[test]
fn a_line_is_reported_once_it_is_complete() {
    let s = Scratch::new("follow-partial");
    let path = s.write("d.log", "done\nhal");
    let (mut f, tail) = Follower::attach(&path).unwrap();
    assert_eq!(tail, ["done"]);
    assert_eq!(f.poll().unwrap(), Vec::<String>::new());
    append(&path, "f a line");
    assert!(f.poll().unwrap().is_empty());
    append(&path, "\nnext\n");
    assert_eq!(f.poll().unwrap(), ["half a line", "next"]);
}

#[test]
fn rotation_reads_the_old_file_to_its_end_then_the_new_one() {
    let s = Scratch::new("follow-rotate");
    let path = s.write("b.log", "start\n");
    let (mut f, _) = Follower::attach(&path).unwrap();
    append(&path, "last of old\n");
    fs::rename(&path, s.join("b.log.1")).unwrap();
    append(&s.join("b.log.1"), "late write to old\n");
    fs::write(&path, "first of new\n").unwrap();
    assert_eq!(
        f.poll().unwrap(),
        ["last of old", "late write to old", "first of new"]
    );
    append(&path, "second of new\n");
    assert_eq!(f.poll().unwrap(), ["second of new"]);
}

#[test]
fn rotation_flushes_an_unfinished_last_line_of_the_old_file() {
    let s = Scratch::new("follow-rotate-partial");
    let path = s.write("b.log", "");
    let (mut f, _) = Follower::attach(&path).unwrap();
    append(&path, "cut off");
    assert!(f.poll().unwrap().is_empty());
    fs::rename(&path, s.join("b.log.1")).unwrap();
    fs::write(&path, "new\n").unwrap();
    assert_eq!(f.poll().unwrap(), ["cut off", "new"]);
}

#[test]
fn a_removed_log_waits_until_it_is_recreated() {
    let s = Scratch::new("follow-removed");
    let path = s.write("b.log", "x\n");
    let (mut f, _) = Follower::attach(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert!(f.poll().unwrap().is_empty());
    assert!(f.poll().unwrap().is_empty());
    fs::write(&path, "back\n").unwrap();
    assert_eq!(f.poll().unwrap(), ["back"]);
}

#[test]
fn truncation_restarts_from_the_start() {
    let s = Scratch::new("follow-truncate");
    let path = s.write("s.log", "a long first line\nanother long line\n");
    let (mut f, _) = Follower::attach(&path).unwrap();
    append(&path, "pending");
    assert!(f.poll().unwrap().is_empty());
    OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&path)
        .unwrap();
    assert!(f.poll().unwrap().is_empty());
    append(&path, "after\n");
    assert_eq!(f.poll().unwrap(), ["after"]);
}

#[test]
fn truncate_and_rewrite_between_polls_reads_the_new_content() {
    let s = Scratch::new("follow-truncate-rewrite");
    let path = s.write("s.log", "a long first line\nanother long line\n");
    let (mut f, _) = Follower::attach(&path).unwrap();
    let mut w = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&path)
        .unwrap();
    w.write_all(b"short\n").unwrap();
    assert_eq!(f.poll().unwrap(), ["short"]);
}

#[test]
fn attach_to_a_missing_file_fails() {
    let s = Scratch::new("follow-missing");
    assert_eq!(
        Follower::attach(&s.join("none.log")).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}
