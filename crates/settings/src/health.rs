//! Desktop-wide health and process diagnostics for the Health section.

use std::path::Path;
use std::process::Command;

use crate::cabbie_status::{self, CABBIE_BIN, CABBIE_SERVICE, CabbieStatus};
use crate::gsettings::DesktopSettings;

#[path = "health_probes.rs"]
mod probes;

use probes::{find_process_pid, systemd_unit_info};

const SNAKE_BIN: &str = "/usr/local/bin/snake";
const SNAKE_SERVICE: &str = "snake.service";
const MENUBAR_BIN: &str = "/usr/local/bin/efny-menubar";
const DOCK_BIN: &str = "/usr/local/bin/efny-dock";
const GTK4_SO: &str = "/usr/local/lib/escapefromny/gio-modules/libefnygtk4menus.so";
const GTK4_ENV_REL: &str = ".config/environment.d/60-escapefromny-gtk4-menus.conf";
const EXT_UUID: &str = "snake@escapefromny";

/// Visual severity for a desktop component status badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentState {
    Healthy,
    Disabled,
    Warning,
    Error,
}

/// One row in the Desktop Components health card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentHealth {
    pub name: String,
    pub detail: String,
    pub badge: String,
    pub state: ComponentState,
}

/// Full point-in-time snapshot of all EscapeFromNY components and `cabbie doctor`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthSnapshot {
    pub components: Vec<ComponentHealth>,
    pub cabbie: CabbieStatus,
}

/// Collects a synchronous health snapshot for all EscapeFromNY components.
pub fn snapshot(settings: &DesktopSettings) -> HealthSnapshot {
    let cabbie = cabbie_status::snapshot();
    let components = vec![
        probe_extension(),
        probe_service("Snake Daemon", SNAKE_BIN, SNAKE_SERVICE, true),
        probe_cabbie(&cabbie, settings.keyboard_enabled),
        probe_hosted_process(
            "Menu Bar",
            MENUBAR_BIN,
            "efny-menubar",
            settings.menubar_enabled,
        ),
        probe_hosted_process("Dock", DOCK_BIN, "efny-dock", settings.dock_enabled),
        probe_gtk4_menus(),
    ];
    HealthSnapshot { components, cabbie }
}

/// Collects [`HealthSnapshot`] on a background thread without blocking the UI.
pub fn snapshot_async(settings: DesktopSettings) -> async_channel::Receiver<HealthSnapshot> {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(snapshot(&settings));
    });
    rx
}

fn probe_extension() -> ComponentHealth {
    let Ok(out) = Command::new("gnome-extensions")
        .args(["info", EXT_UUID])
        .output()
    else {
        return ComponentHealth {
            name: "GNOME Extension".into(),
            detail: format!("{EXT_UUID} (gnome-extensions command unavailable)"),
            badge: "Unknown".into(),
            state: ComponentState::Warning,
        };
    };
    let text = String::from_utf8_lossy(&out.stdout);
    parse_extension_info(&text, out.status.success())
}

fn parse_extension_info(text: &str, ok: bool) -> ComponentHealth {
    if !ok {
        return ComponentHealth {
            name: "GNOME Extension".into(),
            detail: format!("{EXT_UUID} is not installed"),
            badge: "Missing".into(),
            state: ComponentState::Error,
        };
    }
    let mut state_str = String::new();
    let mut version = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("State:") {
            state_str = rest.trim().to_owned();
        } else if let Some(rest) = trimmed.strip_prefix("Version:") {
            version = rest.trim().to_owned();
        }
    }
    let detail = if version.is_empty() {
        EXT_UUID.to_owned()
    } else {
        format!("{EXT_UUID} • v{version}")
    };
    let (badge, state) = match state_str.as_str() {
        "ACTIVE" | "ENABLED" => ("Active".into(), ComponentState::Healthy),
        "INACTIVE" | "DISABLED" => ("Disabled".into(), ComponentState::Disabled),
        "" => ("Unknown".into(), ComponentState::Warning),
        other => (other.to_owned(), ComponentState::Error),
    };
    ComponentHealth {
        name: "GNOME Extension".into(),
        detail,
        badge,
        state,
    }
}

fn probe_service(name: &str, bin: &str, unit: &str, expected: bool) -> ComponentHealth {
    if !Path::new(bin).is_file() {
        return ComponentHealth {
            name: name.into(),
            detail: format!("{bin} not installed"),
            badge: "Not Installed".into(),
            state: ComponentState::Error,
        };
    }
    let (active_state, pid) = systemd_unit_info(unit);
    let (badge, state, detail) = if active_state == "active" {
        let detail = match pid {
            Some(p) => format!("{unit} • PID {p}"),
            None => unit.to_owned(),
        };
        ("Running".into(), ComponentState::Healthy, detail)
    } else if !expected {
        ("Disabled".into(), ComponentState::Disabled, unit.to_owned())
    } else {
        (
            format!("Stopped ({active_state})"),
            ComponentState::Warning,
            unit.to_owned(),
        )
    };
    ComponentHealth {
        name: name.into(),
        detail,
        badge,
        state,
    }
}

fn probe_cabbie(cabbie: &CabbieStatus, enabled: bool) -> ComponentHealth {
    if !cabbie.installed {
        return ComponentHealth {
            name: "Cabbie Remapper".into(),
            detail: format!("{CABBIE_BIN} not installed"),
            badge: "Not Installed".into(),
            state: ComponentState::Disabled,
        };
    }
    let (_, pid) = systemd_unit_info(CABBIE_SERVICE);
    let pid_part = pid.map(|p| format!("PID {p} • ")).unwrap_or_default();
    let mode = if enabled {
        "Mac Keys on"
    } else {
        "Mac Keys off"
    };
    let detail = format!("{pid_part}{mode} • {}", cabbie.summary);
    let (badge, state) = if cabbie.service_active {
        if !enabled {
            ("Standby".into(), ComponentState::Disabled)
        } else if cabbie.failed > 0 {
            ("Issues".into(), ComponentState::Error)
        } else {
            ("Running".into(), ComponentState::Healthy)
        }
    } else if !enabled {
        ("Disabled".into(), ComponentState::Disabled)
    } else {
        (
            format!("Stopped ({})", cabbie.service_state),
            ComponentState::Warning,
        )
    };
    ComponentHealth {
        name: "Cabbie Remapper".into(),
        detail,
        badge,
        state,
    }
}

fn probe_hosted_process(name: &str, bin: &str, proc_name: &str, enabled: bool) -> ComponentHealth {
    if !Path::new(bin).is_file() {
        return ComponentHealth {
            name: name.into(),
            detail: format!("{bin} not installed"),
            badge: "Not Installed".into(),
            state: ComponentState::Error,
        };
    }
    let pid = find_process_pid(bin, proc_name);
    match (pid, enabled) {
        (Some(p), true) => ComponentHealth {
            name: name.into(),
            detail: format!("{bin} • PID {p}"),
            badge: "Running".into(),
            state: ComponentState::Healthy,
        },
        (Some(p), false) => ComponentHealth {
            name: name.into(),
            detail: format!("{bin} • PID {p} (disabled in settings)"),
            badge: "Stopping".into(),
            state: ComponentState::Warning,
        },
        (None, false) => ComponentHealth {
            name: name.into(),
            detail: format!("{bin} • disabled in settings"),
            badge: "Disabled".into(),
            state: ComponentState::Disabled,
        },
        (None, true) => ComponentHealth {
            name: name.into(),
            detail: format!("{bin} • enabled, process not running"),
            badge: "Stopped".into(),
            state: ComponentState::Error,
        },
    }
}

fn probe_gtk4_menus() -> ComponentHealth {
    let so = Path::new(GTK4_SO).is_file();
    let env_file = std::env::var_os("HOME")
        .map(|h| Path::new(&h).join(GTK4_ENV_REL).is_file())
        .unwrap_or(false);
    let (badge, state, detail) = match (so, env_file) {
        (true, true) => (
            "Active".into(),
            ComponentState::Healthy,
            "GIO module & environment.d configured".into(),
        ),
        (true, false) => (
            "Disabled".into(),
            ComponentState::Disabled,
            "Module installed, environment.d entry absent".into(),
        ),
        (false, _) => (
            "Not Installed".into(),
            ComponentState::Disabled,
            "Optional GTK 4 global menu GIO module".into(),
        ),
    };
    ComponentHealth {
        name: "GTK 4 Menus".into(),
        detail,
        badge,
        state,
    }
}

#[cfg(test)]
mod tests {
    use super::probes::parse_systemd_show;
    use super::*;

    #[test]
    fn parses_extension_info_states() {
        let active = "snake@escapefromny\n  Version: 0.2.0\n  State: ACTIVE\n";
        let h = parse_extension_info(active, true);
        assert_eq!(h.state, ComponentState::Healthy);
        assert_eq!(h.badge, "Active");
        assert_eq!(h.detail, "snake@escapefromny • v0.2.0");

        let missing = parse_extension_info("", false);
        assert_eq!(missing.state, ComponentState::Error);
        assert_eq!(missing.badge, "Missing");
    }

    #[test]
    fn parses_systemd_show_properties() {
        assert_eq!(
            parse_systemd_show("MainPID=6105\nActiveState=active\n"),
            ("active".into(), Some(6105))
        );
        assert_eq!(
            parse_systemd_show("MainPID=0\nActiveState=inactive\n"),
            ("inactive".into(), None)
        );
    }
}
