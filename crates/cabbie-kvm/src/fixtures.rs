//! Fixture logs for each product, written for these tests in the format
//! each product's source produces (see `LOGS.md`). Times are local wall
//! clock, as the products write them; tests read them in [`zone`] and run
//! at [`NOW`].
//!
//! - Barrier, Input Leap: `[YYYY-MM-DDTHH:MM:SS] LEVEL: message`, with the
//!   `started server` line printed bare (it is a PRINT-level message).
//! - Synergy 1: same stamp, `started server` at NOTE level.
//! - Deskflow 1.24: same stamp, `started server` at IPC level.
//! - Deskflow 1.27: millisecond stamps, `leaving computer` /
//!   `entering computer`, and no `started server` line at the default level.

use jiff::Timestamp;
use jiff::tz::{Offset, TimeZone};

use crate::product::Product;

/// The tests' local zone: UTC-08:00.
pub fn zone() -> TimeZone {
    TimeZone::fixed(Offset::from_hours(-8).unwrap())
}

/// The tests' "now": 2026-11-26 12:00:00 local, 20:00:00 UTC.
pub const NOW: &str = "2026-11-26T20:00:00Z";

pub fn now() -> Timestamp {
    NOW.parse().unwrap()
}

/// One product's log and command lines.
#[derive(Debug, Clone, Copy)]
pub struct Fixture {
    pub product: Product,
    /// A server session's opening lines; the newest entry is 11:30 local.
    pub server_start: &'static str,
    pub leave: &'static str,
    pub enter: &'static str,
    pub server_argv: &'static [&'static str],
    pub client_argv: &'static [&'static str],
    /// Where the log lives under the test home, or `None` when the product
    /// logs to `/var/log` and the test passes `--log` instead.
    pub home_log: Option<&'static str>,
}

pub const BARRIER: Fixture = Fixture {
    product: Product::Barrier,
    server_start: "\
[2026-11-26T11:02:13] INFO: drag and drop enabled
started server (IPv4/IPv6), waiting for clients
[2026-11-26T11:05:40] NOTE: accepted client connection
[2026-11-26T11:30:00] NOTE: client \"mini\" has connected
",
    leave: "[2026-11-26T11:31:07] INFO: switch from \"tc\" to \"mini\" at 1919,600\n\
            [2026-11-26T11:31:07] INFO: leaving screen\n",
    enter: "[2026-11-26T11:32:44] INFO: switch from \"mini\" to \"tc\" at 0,600\n\
            [2026-11-26T11:32:44] INFO: entering screen\n",
    server_argv: &["/usr/bin/barriers", "-f", "--no-tray", "--debug", "INFO"],
    client_argv: &["/usr/bin/barrierc", "-f", "--no-tray", "--name", "tc"],
    home_log: None,
};

pub const INPUT_LEAP: Fixture = Fixture {
    product: Product::InputLeap,
    server_start: "\
[2026-11-26T10:58:00] INFO: starting server
started server (IPv4/IPv6), waiting for clients
[2026-11-26T11:30:00] NOTE: client \"mini\" has connected
",
    leave: "[2026-11-26T11:31:07] INFO: Leaving screen\n",
    enter: "[2026-11-26T11:32:44] INFO: Entering screen\n",
    server_argv: &["/usr/bin/input-leaps", "-f", "--no-tray", "--name", "tc"],
    client_argv: &["/usr/bin/input-leapc", "-f", "--name", "tc", "10.0.0.2"],
    home_log: None,
};

pub const SYNERGY: Fixture = Fixture {
    product: Product::Synergy,
    server_start: "\
[2026-11-26T11:00:00] NOTE: started server, waiting for clients
[2026-11-26T11:30:00] NOTE: client \"mini\" has connected
",
    leave: "[2026-11-26T11:31:07] INFO: leaving screen\n",
    enter: "[2026-11-26T11:32:44] INFO: entering screen\n",
    server_argv: &["/usr/bin/synergys", "-f", "--no-tray"],
    client_argv: &["/usr/bin/synergyc", "-f", "10.0.0.2"],
    home_log: Some(".config/Synergy/synergy.log"),
};

pub const DESKFLOW_1_24: Fixture = Fixture {
    product: Product::Deskflow,
    server_start: "\
[2026-11-26T11:00:00] IPC: started server, waiting for clients
[2026-11-26T11:30:00] NOTE: new client \"mini\" connected
",
    leave: "[2026-11-26T11:31:07] INFO: leaving screen\n",
    enter: "[2026-11-26T11:32:44] INFO: entering screen\n",
    server_argv: &["/usr/bin/deskflow-core", "server", "--settings", "/x.conf"],
    client_argv: &["/usr/bin/deskflow-core", "client", "--settings", "/x.conf"],
    home_log: Some("deskflow.log"),
};

pub const DESKFLOW_1_27: Fixture = Fixture {
    product: Product::Deskflow,
    server_start: "\
[2026-11-26T11:00:00.017] INFO: starting server on port 24800
[2026-11-26T11:30:00.250] NOTE: new client \"mini\" connected
",
    leave: "[2026-11-26T11:31:07.104] INFO: switch from \"tc\" to \"mini\" at 1919,600\n\
            [2026-11-26T11:31:07.105] INFO: leaving computer\n",
    enter: "[2026-11-26T11:32:44.900] INFO: entering computer\n",
    server_argv: &["/usr/bin/deskflow-core", "server"],
    client_argv: &["/usr/bin/deskflow-core", "client"],
    home_log: Some(".local/state/Deskflow/deskflow.log"),
};

/// Every fixture: each product, and Deskflow in both log dialects.
pub const ALL: [Fixture; 5] = [BARRIER, INPUT_LEAP, SYNERGY, DESKFLOW_1_24, DESKFLOW_1_27];

/// A log line in the one-second stamp format at the given local time.
pub fn stamped(local: &str, message: &str) -> String {
    format!("[{local}] INFO: {message}\n")
}
