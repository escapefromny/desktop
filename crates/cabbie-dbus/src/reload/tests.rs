use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use notify::EventKind;
use notify::event::{AccessKind, AccessMode, CreateKind, ModifyKind, RemoveKind};

use super::watch::{Batch, Msg, debounce_loop, is_change, relevant, target};

/// Counts reloads and reports each one on `done`.
struct Count {
    reloads: usize,
    done: Sender<()>,
}

impl Batch for Count {
    fn relevant(&self, paths: &[PathBuf]) -> bool {
        paths.iter().any(|p| p.starts_with("/keys"))
    }

    fn reload(&mut self) {
        self.reloads += 1;
        let _ = self.done.send(());
    }
}

const BOUND: Duration = Duration::from_secs(10);

/// Runs the loop on its own thread over `rx`; returns the thread and the
/// reload notices.
fn run(rx: Receiver<Msg>, debounce: Duration) -> (thread::JoinHandle<usize>, Receiver<()>) {
    let (done, reloaded) = channel();
    let worker = thread::spawn(move || {
        let mut count = Count { reloads: 0, done };
        debounce_loop(&rx, debounce, &mut count);
        count.reloads
    });
    (worker, reloaded)
}

fn changed(path: &str) -> Msg {
    Msg::Changed(vec![PathBuf::from(path)])
}

#[test]
fn reads_are_not_changes_but_writes_are() {
    assert!(!is_change(&EventKind::Access(AccessKind::Read)));
    assert!(!is_change(&EventKind::Access(AccessKind::Open(
        AccessMode::Any
    ))));
    assert!(!is_change(&EventKind::Access(AccessKind::Close(
        AccessMode::Read
    ))));
    assert!(is_change(&EventKind::Access(AccessKind::Close(
        AccessMode::Write
    ))));
    assert!(is_change(&EventKind::Create(CreateKind::File)));
    assert!(is_change(&EventKind::Modify(ModifyKind::Any)));
    assert!(is_change(&EventKind::Remove(RemoveKind::Folder)));
    assert!(is_change(&EventKind::Any));
}

#[test]
fn a_burst_reloads_once() {
    let (tx, rx) = channel();
    // The whole burst is queued before the loop starts, so it falls in one
    // quiet window whatever the scheduling.
    for _ in 0..5 {
        tx.send(changed("/keys/keymaps/a.toml")).unwrap();
    }
    let (worker, reloaded) = run(rx, Duration::from_millis(20));
    reloaded.recv_timeout(BOUND).expect("one reload");
    tx.send(Msg::Stop).unwrap();
    assert_eq!(worker.join().unwrap(), 1);
}

#[test]
fn each_later_burst_reloads_again() {
    let (tx, rx) = channel();
    let (worker, reloaded) = run(rx, Duration::from_millis(5));
    for _ in 0..3 {
        tx.send(changed("/keys/settings.toml")).unwrap();
        reloaded.recv_timeout(BOUND).expect("a reload per burst");
    }
    tx.send(Msg::Stop).unwrap();
    assert_eq!(worker.join().unwrap(), 3);
}

#[test]
fn stop_inside_the_quiet_window_ends_without_reloading() {
    let (tx, rx) = channel();
    tx.send(changed("/keys/keymaps/a.toml")).unwrap();
    tx.send(Msg::Stop).unwrap();
    let (worker, _) = run(rx, Duration::from_secs(60));
    assert_eq!(worker.join().unwrap(), 0);
}

#[test]
fn irrelevant_changes_do_not_reload() {
    let (tx, rx) = channel();
    tx.send(changed("/elsewhere/file")).unwrap();
    tx.send(changed("/keysmith/file")).unwrap();
    drop(tx);
    let (worker, _) = run(rx, Duration::from_millis(5));
    assert_eq!(worker.join().unwrap(), 0);
}

#[test]
fn a_lost_event_queue_reloads() {
    let (tx, rx) = channel();
    tx.send(Msg::Lost).unwrap();
    let (worker, reloaded) = run(rx, Duration::from_millis(5));
    reloaded.recv_timeout(BOUND).expect("a reload");
    drop(tx);
    assert_eq!(worker.join().unwrap(), 1);
}

#[test]
fn a_burst_that_never_goes_quiet_is_reloaded_anyway() {
    let (tx, rx) = channel();
    let (worker, reloaded) = run(rx, Duration::from_millis(10));
    // Keep changing until the reload happens: it must not wait for quiet.
    let feeder = tx.clone();
    let (stop_feed, stopped) = channel::<()>();
    let feed = thread::spawn(move || {
        while stopped.try_recv().is_err() {
            if feeder.send(changed("/keys/keymaps/busy.toml")).is_err() {
                break;
            }
            thread::yield_now();
        }
    });
    reloaded
        .recv_timeout(BOUND)
        .expect("reloaded within the cap");
    stop_feed.send(()).unwrap();
    feed.join().unwrap();
    tx.send(Msg::Stop).unwrap();
    assert!(worker.join().unwrap() >= 1);
}

#[test]
fn target_is_the_root_or_its_nearest_existing_ancestor() {
    let dir = std::env::temp_dir().join(format!("cabbie-dbus-target-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("a")).unwrap();
    assert_eq!(target(&dir.join("a")), Some((dir.join("a"), true)));
    assert_eq!(target(&dir.join("a/b/c")), Some((dir.join("a"), false)));
    std::fs::write(dir.join("file"), "").unwrap();
    assert_eq!(target(&dir.join("file")), Some((dir.clone(), false)));
    assert_eq!(target(Path::new("relative/missing")), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn relevance_is_inside_a_root_or_above_one() {
    let roots = [
        PathBuf::from("/usr/share/keys"),
        PathBuf::from("/home/u/.config/escapefromny/keys"),
    ];
    let yes = |p: &str| relevant(&roots, &[PathBuf::from(p)]);
    assert!(yes("/usr/share/keys/keymaps/a.toml"));
    assert!(yes("/usr/share/keys"));
    assert!(
        yes("/home/u/.config/escapefromny"),
        "an ancestor being created"
    );
    assert!(yes("/home/u/.config/escapefromny/keys/settings.toml"));
    assert!(!yes("/home/u/.config/escapefromny/keys-old/settings.toml"));
    assert!(!yes("/home/u/.config/other"));
    assert!(!yes("/usr/share/keysmith"));
    assert!(relevant(&roots, &[]), "a rescan");
    assert!(relevant(
        &roots,
        &[PathBuf::from("/x"), PathBuf::from("/usr/share/keys/a")]
    ));
}
