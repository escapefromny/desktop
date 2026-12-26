//! The fixture apps (fixture_gtk4.py, fixture_gtk3.py) and their output
//! file: every action the fixture runs appends one line to it.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::Harness;

pub struct Fixture {
    pub pid: u32,
    pub out: PathBuf,
    /// Time from spawn to the frame being on the registry.
    pub ready_after: Duration,
}

/// Window title of both fixtures.
pub const TITLE: &str = "Snake Fixture";
pub const APP_ID: &str = "org.example.SnakeFixture";

impl Harness {
    /// Starts `fixture_<toolkit>.py` and waits for its frame.
    pub fn spawn_fixture(&mut self, toolkit: &str) -> Fixture {
        let n = std::fs::read_dir(&self.dir).map(|d| d.count()).unwrap_or(0);
        let out = self.dir.join(format!("fixture{n}.out"));
        let script = super::fixture(&format!("fixture_{toolkit}.py"));
        let out_s = out.display().to_string();
        let pid = self.spawn_app(
            &["/usr/bin/python3", "-I", &script],
            &[("FIXTURE_OUT", &out_s)],
        );
        let (_, ready_after) = self.wait_frame(pid);
        let f = Fixture {
            pid,
            out,
            ready_after,
        };
        assert!(
            f.wait_line("ready", 1),
            "fixture never wrote ready\n{}",
            self.logs()
        );
        f
    }
}

impl Fixture {
    pub fn lines(&self) -> Vec<String> {
        std::fs::read_to_string(&self.out)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The lines of actions that ran, without the GTK4 fixture's
    /// observations (focus=, active=, sel:, clipboard).
    pub fn ran(&self) -> Vec<String> {
        self.lines()
            .into_iter()
            .filter(|l| {
                !["focus=", "active=", "sel:", "clipboard"]
                    .iter()
                    .any(|p| l.starts_with(p))
            })
            .collect()
    }

    /// The last `active=` line says the window has the keyboard.
    pub fn active(&self) -> bool {
        self.lines()
            .iter()
            .rev()
            .find(|l| l.starts_with("active="))
            .is_some_and(|l| l == "active=True")
    }

    pub fn count(&self, line: &str) -> usize {
        self.lines().iter().filter(|l| *l == line).count()
    }

    /// Waits up to 2 s until `line` has been written `n` times.
    pub fn wait_line(&self, line: &str, n: usize) -> bool {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(2) {
            if self.count(line) >= n {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.count(line) >= n
    }
}
