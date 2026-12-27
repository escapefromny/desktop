//! With `EFNY_DOCK_DEBUG=1`, the start's steps, each once, and the labels'
//! font said to be found only once it has been looked up, which gpui's
//! start does not wait for.
use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;

use super::*;

/// The `start:` lines of a run's stderr, without their times.
fn steps(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter_map(|l| l.strip_prefix("efny-dock: start: "))
        .map(|l| {
            let (step, ms) = l.rsplit_once(" at ").expect("a time");
            let ms = ms.strip_suffix(" ms").expect("in ms");
            assert!(ms.parse::<u64>().is_ok(), "whole ms in {l:?}");
            step.to_string()
        })
        .collect()
}

const FONT: &str = "found the labels' font";

#[test]
fn with_debug_the_start_says_each_step_it_reached_once_in_order() {
    let s = Scratch::new("steps");
    let hello = format!("{{\"type\":\"hello\",\"version\":{VERSION}}}\n");
    let debug = ("EFNY_DOCK_DEBUG", "1");
    let out = talk(&s, &hello, &[debug]);
    assert_eq!(code(&out), exit::NO_DISPLAY);
    only_hello(&out);
    let stderr = text(&out.stderr);
    assert_eq!(
        steps(&stderr),
        ["wrote its hello", "heard the host's hello"],
        "{stderr}"
    );
    // Past the display check, into gpui, which cannot connect. The fonts
    // are looked up beside it, and the program may end before they are
    // found: if they are, it is said once, after the host's hello.
    let out = talk(
        &s,
        &hello,
        &[debug, ("WAYLAND_DISPLAY", "efny-dock-test-nowhere")],
    );
    assert_eq!(code(&out), exit::NO_DISPLAY);
    let stderr = text(&out.stderr);
    let all = steps(&stderr);
    assert!(all.iter().filter(|s| *s == FONT).count() <= 1, "{stderr}");
    let mut rest = all.clone();
    rest.retain(|s| s != FONT);
    assert_eq!(
        rest,
        ["wrote its hello", "heard the host's hello", "starting gpui"],
        "{stderr}"
    );
    assert!(all.iter().position(|s| s == FONT).is_none_or(|i| i >= 2));
    // And none of it without debug.
    let out = talk(&s, &hello, &[("WAYLAND_DISPLAY", "efny-dock-test-nowhere")]);
    assert!(steps(&text(&out.stderr)).is_empty());
}

/// An executable `name` in `dir` that runs `body` with /bin/sh.
fn tool(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Waits until `path` has a line containing `want`, or the deadline.
fn wait_for(path: &Path, want: &str) -> String {
    let start = Instant::now();
    loop {
        let log = std::fs::read_to_string(path).unwrap_or_default();
        if log.lines().any(|l| l.contains(want)) || start.elapsed() > DEADLINE {
            return log;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn with_debug_the_labels_font_is_said_found_once_it_has_been_looked_up() {
    let s = Scratch::new("font");
    let bin = s.0.join("bin");
    std::fs::create_dir(&bin).unwrap();
    // The program's stderr and what the desktop's tools say they were
    // asked, in one file, line by line in the order they were written.
    let log = s.0.join("log");
    let note = "echo \"tool: $0 $*\" >> \"$EFNY_DOCK_TEST_LOG\"";
    tool(
        &bin,
        "gsettings",
        &format!("{note}\necho \"'Test Sans 11'\""),
    );
    // Slow, but well inside the second the program gives it: a start that
    // waited for the fonts would say so before "starting gpui".
    tool(
        &bin,
        "fc-match",
        &format!("{note}\n/bin/sleep 0.5\nprintf '%s' \"$3\""),
    );
    // A display that takes the connection and never answers: gpui waits
    // in it, and the program lives until it is killed.
    let socket = s.0.join("wayland-silent");
    let _display = UnixListener::bind(&socket).unwrap();
    let mut c = dock(
        &s,
        &[],
        &[
            ("EFNY_DOCK_DEBUG", "1"),
            ("WAYLAND_DISPLAY", socket.to_str().unwrap()),
            ("PATH", bin.to_str().unwrap()),
            ("EFNY_DOCK_TEST_LOG", log.to_str().unwrap()),
        ],
    );
    let stderr = File::options()
        .create(true)
        .append(true)
        .open(&log)
        .unwrap();
    c.stderr(Stdio::from(stderr));
    let mut child = c.spawn().unwrap();
    // stdin stays open: its end would quit the program.
    let mut stdin = child.stdin.take().unwrap();
    let hello = format!("{{\"type\":\"hello\",\"version\":{VERSION}}}\n");
    stdin.write_all(hello.as_bytes()).unwrap();
    let out = wait_for(&log, "the labels' font is");
    let _ = child.kill();
    let _ = child.wait();
    drop(stdin);
    let lines: Vec<&str> = out.lines().collect();
    let at = |want: &str| {
        let found: Vec<usize> = (0..lines.len())
            .filter(|&i| lines[i].contains(want))
            .collect();
        assert_eq!(found.len(), 1, "{want:?} once in:\n{out}");
        found[0]
    };
    let font = at(&format!("start: {FONT} at "));
    let asked = at("gsettings get org.gnome.desktop.interface font-name");
    let matched = at("fc-match -f %{family[0]} Test Sans");
    assert!(at("start: heard the host's hello at ") < asked, "{out}");
    assert!(
        asked < matched && matched < font,
        "found after the lookup:\n{out}"
    );
    let said = lines[at("the labels' font is")];
    assert!(
        said.starts_with("efny-dock: the labels' font is \"Test Sans\", looked up in "),
        "{said}"
    );
    assert!(said.ends_with(" ms"), "{said}");
    assert!(
        at("start: starting gpui at ") < font,
        "gpui started beside the lookup, not after it:\n{out}"
    );
}
