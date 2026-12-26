//! What the bus tests share. Not every test uses all of it.
#![allow(dead_code)]
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use async_channel::Receiver;
use zbus::blocking::{connection::Builder, Connection};

/// A bus of its own, and its address.
pub struct Bus(Child, pub String);

impl Bus {
    pub fn new() -> Bus {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon");
        let mut address = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut address).unwrap();
        Bus(child, address.trim().into())
    }

    pub fn connect(&self) -> Connection {
        connect(&self.1).unwrap()
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn connect(address: &str) -> zbus::Result<Connection> {
    Builder::address(address)?.method_timeout(Duration::from_secs(5)).build()
}

/// The next thing to arrive, within five seconds.
pub fn next<T>(from: &Receiver<T>) -> T {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(n) = from.try_recv() {
            return n;
        }
        assert!(Instant::now() < end, "nothing was heard");
        std::thread::sleep(Duration::from_millis(5));
    }
}
