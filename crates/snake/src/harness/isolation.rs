//! Proof that nothing the harness started talks to the desktop: no
//! process's environment names /run/user, and no unix socket of theirs is
//! connected to the desktop's session bus, a11y bus, Wayland, PipeWire,
//! Pulse, the real system bus or X11.

use std::collections::{BTreeSet, HashMap};

use super::procs::{environ, output};

/// Peer paths that must never appear.
fn forbidden(path: &str) -> bool {
    let p = path.trim_start_matches('@');
    p.starts_with("/run/user/")
        || p.starts_with("/run/dbus/")
        || p.starts_with("/var/run/dbus/")
        || p.starts_with("/tmp/.X11-unix")
}

const BUS_VARS: &[&str] = &[
    "DBUS_SESSION_BUS_ADDRESS",
    "DBUS_SYSTEM_BUS_ADDRESS",
    "AT_SPI_BUS_ADDRESS",
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_RUNTIME_DIR",
];

/// Checks `pids`; Ok(summary) or Err(problems). `scratch` is where every
/// socket of ours should live.
pub fn check(pids: &BTreeSet<i32>, scratch: &str) -> Result<String, String> {
    let mut problems = Vec::new();
    for pid in pids {
        for var in environ(*pid) {
            let Some((k, v)) = var.split_once('=') else {
                continue;
            };
            if BUS_VARS.contains(&k) && (v.contains("/run/user/") || k == "DISPLAY") {
                problems.push(format!("pid {pid}: {k}={v}"));
            }
            if k == "AT_SPI_BUS_ADDRESS" {
                problems.push(format!("pid {pid}: AT_SPI_BUS_ADDRESS is set ({v})"));
            }
        }
    }
    let ss = output(&["/usr/bin/ss", "-xpnH"]).map_err(|e| format!("ss: {e}"))?;
    // inode → local address, for every unix socket on the machine we can see.
    let mut local: HashMap<String, String> = HashMap::new();
    let mut ours = Vec::new();
    for line in ss.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 8 {
            continue;
        }
        local.insert(f[5].to_string(), f[4].to_string());
        let procs = f[8..].join(" ");
        if pids.iter().any(|p| procs.contains(&format!("pid={p},"))) {
            ours.push((f[4].to_string(), f[7].to_string(), f[6].to_string(), procs));
        }
    }
    let mut peers = BTreeSet::new();
    for (own, peer_inode, peer_addr, procs) in &ours {
        let peer = match peer_addr.as_str() {
            "*" => local.get(peer_inode).cloned().unwrap_or_else(|| "*".into()),
            p => p.to_string(),
        };
        for path in [own, &peer] {
            if forbidden(path) {
                problems.push(format!("{procs}: socket {path}"));
            }
            if path != "*" && !path.contains(scratch) {
                peers.insert(path.clone());
            }
        }
    }
    if problems.is_empty() {
        Ok(format!(
            "pids={} sockets={} outside scratch: {:?}",
            pids.len(),
            ours.len(),
            peers
        ))
    } else {
        Err(problems.join("\n"))
    }
}
