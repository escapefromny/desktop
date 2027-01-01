//! What the shell and the bar say to each other: JSON objects, one to a line.
//! `extension/src/menubar/protocol.ts` is the other end. A change to a
//! message bumps the version; a new one need not, as either end passes over
//! what it does not know.
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;

/// What to do to a window, by the names the extension has for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum WindowAct {
    Minimize,
    ToggleMaximize,
    ToggleAbove,
    ToggleSticky,
    ToggleFullscreen,
    Workspace { index: u32 },
    Monitor { index: u32 },
    HideApp,
    HideOthers,
    ShowAll,
    QuitApp,
    CloseWindow,
}

/// How a window is, and what there is to move it to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub maximized: bool,
    pub above: bool,
    pub sticky: bool,
    pub fullscreen: bool,
    pub workspace_count: u32,
    /// None when it is on no single one.
    pub workspace_index: Option<u32>,
    pub monitor_count: u32,
    /// -1 for none.
    pub monitor_index: i64,
}

/// From the shell.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum FromShell {
    Hello { version: u32 },
    Screen { width: u32, height: u32 },
    Window { id: u32, facts: Option<Facts> },
    /// Whether the overview is up.
    Overview { shown: bool },
    /// What the wallpaper behind the bar is on the whole.
    Backdrop { red: u8, green: u8, blue: u8 },
    Ping { id: u64 },
}

/// To the shell. `window` is the one whose menus the bar showed.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ToShell {
    Hello { version: u32 },
    Pong { id: u64 },
    Act { window: u32, act: WindowAct },
    /// Press `keys`, a GTK accelerator, in it.
    Keys { window: u32, keys: String },
    /// Something was started, which the overview would hide.
    LeaveOverview,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_extension_writes() {
        let read = |s: &str| serde_json::from_str::<FromShell>(s).unwrap();
        assert_eq!(read(r#"{"type":"hello","version":1}"#), FromShell::Hello { version: 1 });
        assert_eq!(read(r#"{"type":"screen","width":1920,"height":1080}"#), FromShell::Screen { width: 1920, height: 1080 });
        assert_eq!(read(r#"{"type":"overview","shown":true}"#), FromShell::Overview { shown: true });
        assert_eq!(read(r#"{"type":"window","id":0,"facts":null}"#), FromShell::Window { id: 0, facts: None });
        let facts = r#"{"type":"window","id":7,"facts":{"maximized":true,"above":false,"sticky":false,"fullscreen":false,
            "workspaceCount":2,"workspaceIndex":null,"monitorCount":1,"monitorIndex":-1,"later":1}}"#;
        let expected = Facts { maximized: true, workspace_count: 2, monitor_count: 1, monitor_index: -1, ..Facts::default() };
        assert_eq!(read(facts), FromShell::Window { id: 7, facts: Some(expected) });
        assert!(serde_json::from_str::<FromShell>(r#"{"type":"later"}"#).is_err());
    }

    #[test]
    fn writes_what_the_extension_reads() {
        let write = |m: &ToShell| serde_json::to_string(m).unwrap();
        assert_eq!(write(&ToShell::Hello { version: 1 }), r#"{"type":"hello","version":1}"#);
        assert_eq!(write(&ToShell::LeaveOverview), r#"{"type":"leave-overview"}"#);
        assert_eq!(write(&ToShell::Act { window: 7, act: WindowAct::QuitApp }), r#"{"type":"act","window":7,"act":{"kind":"quit-app"}}"#);
        assert_eq!(
            write(&ToShell::Act { window: 7, act: WindowAct::Workspace { index: 1 } }),
            r#"{"type":"act","window":7,"act":{"kind":"workspace","index":1}}"#
        );
        assert_eq!(write(&ToShell::Keys { window: 7, keys: "<Primary>c".into() }), r#"{"type":"keys","window":7,"keys":"<Primary>c"}"#);
    }
}
