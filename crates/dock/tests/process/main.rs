//! The program as the host and the installer run it: its command line, the
//! handshake and its exit statuses, without a display. The environment is
//! cleared, so no test can reach a live session.
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use efny_dock::exit;
use efny_dock::protocol::{ProgramMessage, VERSION, decode_program};

const DEADLINE: Duration = Duration::from_secs(20);

/// A directory of the test's own, removed when it is dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("efny-dock-process-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dock(scratch: &Scratch, args: &[&str], env: &[(&str, &str)]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_efny-dock"));
    c.args(args)
        .env_clear()
        .env("HOME", &scratch.0)
        .env("XDG_RUNTIME_DIR", &scratch.0)
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}

/// Waits for `child`, killing it at the deadline (a hang fails the test).
fn finish(mut child: Child) -> Output {
    let start = Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        if start.elapsed() > DEADLINE {
            let _ = child.kill();
            let out = child.wait_with_output().unwrap();
            panic!(
                "still running after {DEADLINE:?}; stderr: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Runs with `input` on stdin, which then ends.
fn talk(scratch: &Scratch, input: &str, env: &[(&str, &str)]) -> Output {
    let mut child = dock(scratch, &[], env).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // The program may exit before reading it all: a broken pipe is fine.
    let _ = stdin.write_all(input.as_bytes());
    drop(stdin);
    finish(child)
}

fn code(out: &Output) -> u8 {
    out.status.code().expect("exited, not killed") as u8
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// stdout is the program's hello and nothing else.
fn only_hello(out: &Output) {
    let stdout = text(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 1, "{stdout:?}");
    assert_eq!(
        decode_program(lines[0].as_bytes()).unwrap(),
        ProgramMessage::Hello { version: VERSION }
    );
    assert!(stdout.ends_with('\n'));
}

/// glibc's thread pools are most of what an idle dock takes
/// (`efnyui::thrift`): it runs with few of them, unless told how many.
#[cfg(target_os = "linux")]
#[test]
fn runs_with_few_memory_pools_unless_told() {
    use efnyui::thrift::POOLS;
    use std::io::{BufRead, BufReader};
    let s = Scratch::new("pools");
    for (given, runs_with) in [(None, "2"), (Some("7"), "7")] {
        let env: Vec<_> = given.iter().map(|n| (POOLS, *n)).collect();
        let mut child = dock(&s, &[], &env).spawn().unwrap();
        // Its hello comes from the program that has started again.
        let mut out = BufReader::new(child.stdout.take().unwrap());
        out.read_line(&mut String::new()).unwrap();
        let environ = std::fs::read(format!("/proc/{}/environ", child.id())).unwrap();
        drop(child.stdin.take());
        finish(child);
        let want = format!("{POOLS}={runs_with}");
        assert!(
            environ.split(|b| *b == 0).any(|v| v == want.as_bytes()),
            "not {want}"
        );
    }
}

#[test]
fn version_prints_one_line_and_starts_nothing() {
    let s = Scratch::new("version");
    for flag in ["--version", "-V"] {
        // stdin stays open and unwritten: the program must not wait on it.
        let mut child = dock(&s, &[flag], &[]).spawn().unwrap();
        let stdin = child.stdin.take();
        let out = finish(child);
        drop(stdin);
        assert_eq!(code(&out), exit::OK);
        assert_eq!(
            text(&out.stdout),
            format!("efny-dock {}\n", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(text(&out.stderr), "");
    }
}

#[test]
fn unknown_arguments_are_an_error_that_says_so() {
    let s = Scratch::new("usage");
    for args in [
        &["--hosted", "1920"][..],
        &["--debug"],
        &["--version", "--version"],
        &[""],
    ] {
        let out = finish(dock(&s, args, &[]).spawn().unwrap());
        assert_eq!(code(&out), exit::USAGE, "{args:?}");
        assert_eq!(text(&out.stdout), "", "nothing on stdout for {args:?}");
        let stderr = text(&out.stderr);
        assert!(
            stderr.starts_with("efny-dock: ") && stderr.contains("--version"),
            "{stderr}"
        );
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
    }
}

#[test]
fn stdin_ending_before_the_hello_is_a_quiet_success() {
    let s = Scratch::new("eof");
    for input in ["", "{\"type\":\"hel"] {
        let out = talk(&s, input, &[]);
        assert_eq!(code(&out), exit::OK, "{input:?}");
        only_hello(&out);
        assert_eq!(text(&out.stderr), "", "quiet without debug for {input:?}");
    }
    let out = talk(&s, "", &[("EFNY_DOCK_DEBUG", "1")]);
    assert_eq!(code(&out), exit::OK);
    assert!(
        text(&out.stderr).contains("stdin ended before the host's hello"),
        "{}",
        text(&out.stderr)
    );
}

#[test]
fn stdin_that_cannot_be_read_is_a_failure_that_says_so() {
    let s = Scratch::new("unreadable");
    // A directory opens, and every read of it fails (EISDIR).
    let dir = std::fs::File::open(&s.0).unwrap();
    let mut c = dock(&s, &[], &[]);
    c.stdin(Stdio::from(dir));
    let out = finish(c.spawn().unwrap());
    assert_eq!(code(&out), exit::FAILURE);
    only_hello(&out);
    let stderr = text(&out.stderr);
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(
        stderr.starts_with("efny-dock: could not read stdin: "),
        "{stderr}"
    );
}

#[test]
fn a_first_line_that_is_not_this_hello_exits_with_the_protocol_status() {
    let s = Scratch::new("mismatch");
    let other = VERSION + 1;
    let wrong = format!("{{\"type\":\"hello\",\"version\":{other}}}\n");
    let lines = [
        wrong.as_str(),
        "{\"type\":\"hello\",\"version\":0}\n",
        "{\"type\":\"ping\",\"id\":1}\n",
        "garbage\n",
        "\n",
        "[1,2,3]\n",
    ];
    for line in lines {
        // The host's later lines are never read.
        let out = talk(&s, &format!("{line}{{\"type\":\"ping\",\"id\":2}}\n"), &[]);
        assert_eq!(code(&out), exit::PROTOCOL, "{line:?}");
        assert_eq!(i32::from(code(&out)), efny_dock::protocol::EXIT_PROTOCOL);
        only_hello(&out);
        let stderr = text(&out.stderr);
        assert_eq!(stderr.lines().count(), 1, "one line for {line:?}: {stderr}");
        assert!(stderr.starts_with("efny-dock: "), "{stderr}");
    }
    let out = talk(&s, &wrong, &[]);
    assert!(
        text(&out.stderr).contains(&format!("version {other}")),
        "{}",
        text(&out.stderr)
    );
}

#[test]
fn without_a_display_it_says_so_and_exits_with_its_own_status() {
    let s = Scratch::new("nodisplay");
    let hello = format!("{{\"type\":\"hello\",\"version\":{VERSION}}}\n");
    let out = talk(&s, &hello, &[]);
    assert_eq!(code(&out), exit::NO_DISPLAY);
    only_hello(&out);
    let stderr = text(&out.stderr);
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.contains("WAYLAND_DISPLAY"), "{stderr}");
    // A display named but not there: gpui's connect fails inside it, and
    // that is the same status, one line and no panic message.
    let out = talk(&s, &hello, &[("WAYLAND_DISPLAY", "efny-dock-test-nowhere")]);
    assert_eq!(code(&out), exit::NO_DISPLAY);
    only_hello(&out);
    let stderr = text(&out.stderr);
    assert!(
        stderr.contains("could not connect to the display"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("panicked") && !stderr.contains("RUST_BACKTRACE"),
        "{stderr}"
    );
}

mod steps;
