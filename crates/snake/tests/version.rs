//! `snake --version`: the product version (MR-13), printed without
//! starting the daemon. The binary runs with a scrubbed environment and a
//! session bus address that leads nowhere, so a build that ignored the
//! flag would fail to connect rather than reach a real bus.

use std::process::Command;

fn snake(flag: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_snake"))
        .arg(flag)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/snake-version-test",
        )
        .output()
        .unwrap()
}

#[test]
fn version_prints_the_product_version_and_exits() {
    for flag in ["--version", "-V"] {
        let out = snake(flag);
        assert_eq!(out.status.code(), Some(0), "{flag}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "snake 0.2.0\n", "{flag}");
        assert_eq!(String::from_utf8_lossy(&out.stderr), "", "{flag}");
    }
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.2.0");
}
