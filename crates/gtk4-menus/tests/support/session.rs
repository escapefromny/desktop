//! The nested session: buses, the headless shell with the probe, and apps
//! launched into it.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::{
    App, CHILD_LIMIT_S, Win, module_so, parent_of, parse_windows, processes_in_group,
    processes_with_runtime_dir, read, scratch, support_dir, wait_for,
};

#[derive(Debug)]
pub struct Session {
    pub dir: PathBuf,
    pub module_dir: PathBuf,
    pub shell_module_log: PathBuf,
}

impl Session {
    /// Starts the nested shell, with the module offered to gnome-shell
    /// itself (it must stay inert there), and waits for the probe.
    pub fn up(name: &str) -> Session {
        let dir = scratch().join(format!("gm-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        assert!(
            dir.join("run/wl-gtk4menus").as_os_str().len() < 100,
            "scratch path too long for unix sockets: {}",
            dir.display()
        );
        let module_dir = dir.join("mod");
        std::fs::create_dir_all(&module_dir).unwrap();
        std::fs::copy(module_so(), module_dir.join("libefnygtk4menus.so")).expect("copy module");
        let shell_module_log = dir.join("shell-module.log");
        let shell_env = format!(
            "GIO_EXTRA_MODULES={} EFNY_GTK4_MENUS_LOG={}",
            module_dir.display(),
            shell_module_log.display()
        );
        let s = Session {
            dir,
            module_dir,
            shell_module_log,
        };
        let out = Command::new("timeout")
            .args(["60", "sh"])
            .arg(support_dir().join("nested.sh"))
            .args(["up".as_ref(), s.dir.as_os_str()])
            .env("NESTED_SHELL_ENV", shell_env)
            .env("NESTED_LIMIT", CHILD_LIMIT_S)
            .output()
            .expect("nested.sh up");
        assert!(
            out.status.success(),
            "nested.sh up failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            wait_for(30, || s.try_windows()).is_some(),
            "probe never answered; shell log:\n{}",
            read(&s.dir.join("log/shell.log"))
        );
        s
    }

    /// The environment of an app in the session, as `nested.sh env` gives it.
    pub fn app_env(&self) -> Vec<(String, String)> {
        let out = Command::new("sh")
            .arg(support_dir().join("nested.sh"))
            .args(["env".as_ref(), self.dir.as_os_str()])
            .output()
            .expect("nested.sh env");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    pub fn bus(&self) -> String {
        format!("unix:path={}", self.dir.join("run/bus").display())
    }

    /// `gdbus call` on the nested bus; Ok(stdout) or Err(stderr).
    pub fn call(
        &self,
        dest: &str,
        path: &str,
        method: &str,
        args: &[&str],
    ) -> Result<String, String> {
        let out = Command::new("timeout")
            .args([
                "10",
                "gdbus",
                "call",
                "-a",
                &self.bus(),
                "-d",
                dest,
                "-o",
                path,
                "-m",
                method,
            ])
            .args(args)
            .stdin(Stdio::null())
            .output()
            .expect("gdbus");
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).into_owned())
        }
    }

    fn try_windows(&self) -> Option<Vec<Win>> {
        let out = self
            .call(
                "org.gnome.Shell",
                "/com/escapefromny/Gtk4MenusProbe",
                "com.escapefromny.Gtk4MenusProbe.Windows",
                &[],
            )
            .ok()?;
        Some(parse_windows(&out))
    }

    pub fn windows(&self) -> Vec<Win> {
        self.try_windows().expect("probe")
    }

    /// The first window of the app launched as `pid` (the `timeout`
    /// wrapper: the window's pid is its child), once it has a size.
    pub fn window_of(&self, pid: u32) -> Win {
        let mine = |w: &Win| {
            (w.pid == pid || parent_of(w.pid) == Some(pid)) && w.size.0 > 0 && w.size.1 > 0
        };
        wait_for(20, || self.windows().into_iter().find(mine))
            .unwrap_or_else(|| panic!("no window for pid {pid}: {:?}", self.windows()))
    }

    /// Launches `argv` in the session, in its own process group, with the
    /// module (GIO_EXTRA_MODULES) if `with_module`, logging the module to
    /// `<name>.module.log` and the app's output to `<name>.log`.
    pub fn launch(
        &self,
        name: &str,
        argv: &[&str],
        extra: &[(&str, &str)],
        with_module: bool,
    ) -> App {
        use std::os::unix::process::CommandExt;
        let log = self.dir.join(format!("{name}.log"));
        let module_log = self.dir.join(format!("{name}.module.log"));
        let out = std::fs::File::create(&log).unwrap();
        let mut cmd = Command::new("timeout");
        cmd.arg(CHILD_LIMIT_S)
            .args(argv)
            .env_clear()
            .envs(self.app_env());
        // The keyfile backend reads through GIO's VFS; apps use memory.
        cmd.env("GSETTINGS_BACKEND", "memory")
            .env("EFNY_GTK4_MENUS_LOG", &module_log);
        if with_module {
            cmd.env("GIO_EXTRA_MODULES", &self.module_dir);
        }
        cmd.envs(extra.iter().copied());
        cmd.stdin(Stdio::null())
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .process_group(0);
        let child = cmd.spawn().expect("spawn app");
        App {
            pid: child.id(),
            log,
            module_log,
            child: std::cell::RefCell::new(child),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let group: Option<u32> = read(&self.dir.join("sid")).trim().parse().ok();
        let _ = Command::new("timeout")
            .args(["30", "sh"])
            .arg(support_dir().join("nested.sh"))
            .args(["down".as_ref(), self.dir.as_os_str()])
            .output();
        // Gone: the session's process group, and anything that left it
        // (it still has the session's XDG_RUNTIME_DIR).
        let left = || {
            let mut left = processes_with_runtime_dir(&self.dir.join("run"));
            if let Some(g) = group {
                left.extend(processes_in_group(g));
            }
            left
        };
        let clean = wait_for(10, || left().is_empty().then_some(()));
        if clean.is_none() && !std::thread::panicking() {
            panic!("processes of the session left: {:?}", left());
        }
        if !std::thread::panicking() && std::env::var_os("EFNY_GTK4_MENUS_KEEP").is_none() {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}
