//! Bringing a harness up: buses, a11y bus, display; each step waits for
//! readiness with a deadline and panics with the logs (Drop cleans up).

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{a11y, crash, Harness};

/// The headless display, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    /// Buses only (and the a11y bus if asked for).
    None,
    /// `gnome-shell --headless --wayland --no-x11`: GTK4 apps get AT-SPI.
    Shell,
    /// GTK3 `broadwayd` on 127.0.0.1: GTK3 apps get AT-SPI (GTK4 do not).
    Broadway,
}

const WL: &str = "wl-efny";

fn have(path: &str) -> bool {
    Path::new(path).exists()
}

fn wait_until(limit: Duration, mut ready: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    ready()
}

fn bus_conf(kind: &str, socket: &Path, svc: &Path) -> String {
    format!(
        r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>{kind}</type>
  <listen>unix:path={}</listen>
  <auth>EXTERNAL</auth>
  <servicedir>{}</servicedir>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
"#,
        socket.display(),
        svc.display()
    )
}

/// A fresh directory `<base>/efny-XXXXXX`, removed on drop unless kept.
pub struct Scratch(Option<PathBuf>);

impl Scratch {
    /// `mkdtemp(3)` under `base`.
    fn new(base: &Path) -> std::io::Result<Scratch> {
        use std::os::unix::ffi::OsStrExt;
        let mut template = base.join("efny-XXXXXX").as_os_str().as_bytes().to_vec();
        template.push(0);
        // SAFETY: a NUL-terminated, writable template that mkdtemp fills in.
        let made = unsafe { libc::mkdtemp(template.as_mut_ptr().cast()) };
        if made.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        template.pop();
        let path = PathBuf::from(std::ffi::OsStr::from_bytes(&template));
        Ok(Scratch(Some(path)))
    }

    pub fn path(&self) -> &Path {
        self.0.as_deref().expect("a scratch dir not yet kept")
    }

    /// Hands the directory over; it is no longer removed on drop.
    pub fn keep(mut self) -> PathBuf {
        self.0.take().expect("a scratch dir not yet kept")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}

/// Creates `$S` under `base` with its subdirectories. Until the caller
/// takes it over (`Scratch::keep`, once the `Harness` and its Drop exist),
/// the returned guard removes it, also when a step here panics.
/// `sabotage` names a subdirectory to block with a file, so tests can make
/// a step fail.
pub fn make_scratch(base: &Path, sabotage: Option<&str>) -> Scratch {
    let scratch = Scratch::new(base).expect("scratch dir");
    let dir = scratch.path();
    // sun_path is 108 bytes; the deepest socket is about 45 bytes below
    // $S ($S/cache/ibus/dbus-XXXXXXXX, $S/run/at-spi/bus).
    if dir.as_os_str().len() > 60 {
        panic!(
            "{} is too long for unix sockets; set SNAKE_HARNESS_TMP",
            dir.display()
        );
    }
    if let Some(sub) = sabotage {
        std::fs::write(dir.join(sub), "").unwrap();
    }
    for sub in ["home", "cfg", "data", "cache", "run", "svc"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir.join("run"), std::fs::Permissions::from_mode(0o700)).unwrap();
    scratch
}

impl Harness {
    /// Buses, the a11y bus and `display`. None (after a message) when a
    /// needed program is not installed, so machines without GNOME skip.
    pub fn start(display: Display) -> Option<Harness> {
        Harness::start_with(display, true)
    }

    /// As `start`; `atspi: false` leaves out at-spi-bus-launcher.
    pub fn start_with(display: Display, atspi: bool) -> Option<Harness> {
        let mut need = vec!["/usr/bin/dbus-daemon"];
        if atspi {
            need.push("/usr/libexec/at-spi-bus-launcher");
        }
        match display {
            Display::Shell => need.push("/usr/bin/gnome-shell"),
            Display::Broadway => need.push("/usr/bin/broadwayd"),
            Display::None => {}
        }
        if let Some(missing) = need.iter().find(|p| !have(p)) {
            eprintln!("[harness] skipped: {missing} is not installed");
            return None;
        }
        let base = std::env::var("SNAKE_HARNESS_TMP").unwrap_or_else(|_| "/tmp".into());
        let scratch = make_scratch(Path::new(&base), None);
        let mut h = Harness {
            // From here the Harness's Drop removes it.
            dir: scratch.keep(),
            session_address: String::new(),
            system_address: String::new(),
            a11y_address: String::new(),
            pgid: 0,
            daemons: Vec::new(),
            apps: Vec::new(),
            display_env: Vec::new(),
            crash: crash::CrashWatch::start(),
            down: false,
        };
        h.session_address = h.start_bus("session", "bus");
        h.system_address = h.start_bus("system", "sys");
        if atspi {
            h.start_atspi();
        }
        match display {
            Display::Shell => h.start_shell(),
            Display::Broadway => h.start_broadway(),
            Display::None => {}
        }
        Some(h)
    }

    /// A private dbus-daemon of `kind` at `$S/run/<socket>`, with an empty
    /// service dir: nothing can be bus-activated on it. Returns its address.
    pub fn start_bus(&mut self, kind: &str, socket: &str) -> String {
        let sock = self.dir.join("run").join(socket);
        let conf = self.dir.join(format!("{socket}.conf"));
        std::fs::write(&conf, bus_conf(kind, &sock, &self.dir.join("svc"))).unwrap();
        let conf_arg = format!("--config-file={}", conf.display());
        self.spawn_daemon(
            &format!("dbus-{socket}"),
            &["/usr/bin/dbus-daemon", &conf_arg, "--nofork", "--nopidfile"],
            &[],
        );
        if !wait_until(Duration::from_secs(5), || sock.exists()) {
            panic!("{kind} bus did not start\n{}", self.logs());
        }
        format!("unix:path={}", sock.display())
    }

    /// at-spi-bus-launcher on the private session bus. It owns org.a11y.Bus
    /// there and starts its own dbus-daemon at `$S/run/at-spi/bus`; the
    /// registry is bus-activated on that bus. No `--a11y=1`: like the
    /// owner's desktop, accessibility stays off (`IsEnabled` false) and
    /// GTK4 still publishes its tree (F2).
    fn start_atspi(&mut self) {
        self.spawn_daemon(
            "atspi",
            &["/usr/libexec/at-spi-bus-launcher", "--launch-immediately"],
            &[],
        );
        let session = self.session();
        let mut addr = String::new();
        let ok = wait_until(Duration::from_secs(5), || {
            a11y::a11y_address(&session).map(|a| addr = a).is_ok()
        });
        if !ok {
            panic!("a11y bus did not start\n{}", self.logs());
        }
        self.a11y_address = addr;
    }

    fn start_shell(&mut self) {
        let wl = format!("--wayland-display={WL}");
        self.spawn_daemon(
            "shell",
            &[
                "/usr/bin/gnome-shell",
                "--headless",
                "--wayland",
                "--no-x11",
                &wl,
                "--virtual-monitor",
                "1024x768",
            ],
            &[
                ("XDG_SESSION_TYPE", "wayland"),
                ("XDG_CURRENT_DESKTOP", "GNOME"),
            ],
        );
        let sock = self.dir.join("run").join(WL);
        if !wait_until(Duration::from_secs(15), || sock.exists()) {
            panic!("gnome-shell did not start\n{}", self.logs());
        }
        self.display_env = vec![
            ("GDK_BACKEND".into(), "wayland".into()),
            ("WAYLAND_DISPLAY".into(), WL.into()),
        ];
    }

    /// GTK3 broadwayd, HTTP on 127.0.0.1 at a port that was free a moment
    /// ago; retried with a new port if it does not come up.
    fn start_broadway(&mut self) {
        for attempt in 0..3 {
            let port = TcpListener::bind("127.0.0.1:0")
                .and_then(|l| l.local_addr())
                .map(|a| a.port().to_string())
                .expect("a free port");
            let label = format!("broadway{attempt}");
            let log = self.dir.join(format!("{label}.log"));
            self.spawn_daemon(
                &label,
                &[
                    "/usr/bin/broadwayd",
                    "--address",
                    "127.0.0.1",
                    "--port",
                    &port,
                    ":1",
                ],
                &[],
            );
            // GTK3 broadwayd's socket is abstract, so its log line is the
            // readiness check.
            let up = wait_until(Duration::from_secs(5), || {
                std::fs::read_to_string(&log)
                    .is_ok_and(|t| t.lines().any(|l| l.starts_with("Listening on")))
            });
            if up {
                self.display_env = vec![
                    ("GDK_BACKEND".into(), "broadway".into()),
                    ("BROADWAY_DISPLAY".into(), ":1".into()),
                ];
                return;
            }
            self.stop_daemon(&label);
        }
        panic!("broadwayd did not start\n{}", self.logs());
    }
}
