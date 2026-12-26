//! A private session bus for running real snake processes against: its own
//! dbus-daemon, which nothing else uses, so the tests never touch the
//! desktop's bus. Everything a test starts is stopped when it is dropped,
//! including on a failed assertion, and the bus's socket lives in the
//! test's own temp dir, which is removed with it.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use zbus::blocking::{connection, fdo::DBusProxy, Connection};
use zbus::names::BusName;

pub const REGISTRAR: &str = "com.canonical.AppMenu.Registrar";
pub const SNAKE: &str = "com.escapefromny.snake";

/// A dbus-daemon of the tests' own, stopped on drop.
pub struct Bus {
    daemon: Child,
    pub address: String,
    dir: PathBuf,
}

impl Bus {
    pub fn new(tag: &str) -> Self {
        Self::start(tag, None)
    }

    /// A bus whose only bus-activatable services are `services` (name,
    /// command line), each a `.service` file in the bus's own temp dir.
    pub fn with_services(tag: &str, services: &[(&str, &str)]) -> Self {
        Self::start(tag, Some(services))
    }

    fn start(tag: &str, services: Option<&[(&str, &str)]>) -> Self {
        let dir = std::env::temp_dir().join(format!("snake-bus-{tag}-{}", std::process::id()));
        let socket = dir.join("bus");
        // sun_path holds 108 bytes, including the terminating NUL. Checked
        // before anything is created, since nothing cleans up after a panic
        // here.
        assert!(
            socket.as_os_str().len() < 108,
            "the bus socket path {} is too long for a unix socket; set a shorter TMPDIR",
            socket.display()
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("home")).unwrap();
        let log = dir.join("dbus-daemon.log");
        let config = match services {
            None => vec!["--session".to_string(), format!("--address=unix:path={}", socket.display())],
            Some(services) => vec![format!("--config-file={}", private_config(&dir, &socket, services).display())],
        };
        let mut daemon = Command::new("dbus-daemon")
            .args(["--nofork", "--nopidfile", "--print-address=1"])
            .args(config)
            .stdout(Stdio::piped())
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .expect("dbus-daemon must be installed to run the bus tests");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim().to_owned();
        let bus = Bus {
            daemon,
            address,
            dir,
        };
        assert!(
            !bus.address.is_empty(),
            "dbus-daemon printed no address:\n{}",
            std::fs::read_to_string(log).unwrap_or_default()
        );
        bus
    }

    /// A client connection to this bus.
    pub fn connect(&self) -> Connection {
        connection::Builder::address(self.address.as_str())
            .unwrap()
            .build()
            .unwrap()
    }

    /// The unique name that owns `name`, if any.
    pub fn owner(&self, name: &str) -> Option<String> {
        let conn = self.connect();
        let proxy = DBusProxy::new(&conn).unwrap();
        let name = BusName::try_from(name).unwrap();
        proxy
            .get_name_owner(name)
            .ok()
            .map(|owner| owner.to_string())
    }

    /// The HOME snake runs with, inside this bus's temp dir.
    pub fn home(&self) -> PathBuf {
        self.dir.join("home")
    }

    /// Starts the built snake binary on this bus.
    pub fn snake(&self) -> Snake {
        self.snake_with(&[])
    }

    /// Starts snake with extra environment variables.
    pub fn snake_with(&self, env: &[(&str, &str)]) -> Snake {
        self.snake_to(env, Stdio::null())
    }

    /// Starts snake with extra environment variables, its stdout (its
    /// log) in `snake.out` in the bus's temp dir (`snake_out`).
    pub fn snake_logged(&self, env: &[(&str, &str)]) -> Snake {
        self.snake_to(env, std::fs::File::create(self.dir.join("snake.out")).unwrap().into())
    }

    /// What `snake_logged`'s snake has written to stdout so far.
    pub fn snake_out(&self) -> String {
        std::fs::read_to_string(self.dir.join("snake.out")).unwrap_or_default()
    }

    /// A path in the bus's temp dir, removed with it.
    pub fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    fn snake_to(&self, env: &[(&str, &str)], stdout: Stdio) -> Snake {
        let child = Command::new(env!("CARGO_BIN_EXE_snake"))
            .env_clear()
            .env("DBUS_SESSION_BUS_ADDRESS", &self.address)
            .env("HOME", self.dir.join("home"))
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .envs(env.iter().copied())
            .stdout(stdout)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Snake { child }
    }

    /// Waits until `name` has an owner, and returns it.
    pub fn wait_owned(&self, name: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(owner) = self.owner(name) {
                return owner;
            }
            assert!(Instant::now() < deadline, "{name} never got an owner");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A session bus configuration of the bus's own: `services` are the only
/// bus-activatable names (none from the system's service dirs).
fn private_config(dir: &std::path::Path, socket: &std::path::Path, services: &[(&str, &str)]) -> PathBuf {
    let svc = dir.join("services");
    std::fs::create_dir_all(&svc).unwrap();
    for (name, exec) in services {
        let text = format!("[D-BUS Service]\nName={name}\nExec={exec}\n");
        std::fs::write(svc.join(format!("{name}.service")), text).unwrap();
    }
    let conf = dir.join("bus.conf");
    let text = format!(
        r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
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
    );
    std::fs::write(&conf, text).unwrap();
    conf
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A running snake, killed and reaped on drop. snake does not exit when its
/// bus goes away, so a test that fails without this would leave it behind.
pub struct Snake {
    child: Child,
}

impl Snake {
    /// Waits up to `limit` for snake to exit.
    pub fn wait_exit(&mut self, limit: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// What snake wrote to stderr; kills it first if it is still running.
    pub fn stderr(&mut self) -> String {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let mut err = String::new();
        if let Some(mut pipe) = self.child.stderr.take() {
            pipe.read_to_string(&mut err).unwrap();
        }
        err
    }

    /// Sends `signal` (a name `kill` accepts, such as TERM) to snake.
    pub fn signal(&self, signal: &str) {
        let status = Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(self.child.id().to_string())
            .status()
            .unwrap();
        assert!(status.success(), "kill -{signal} failed");
    }
}

impl Drop for Snake {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
