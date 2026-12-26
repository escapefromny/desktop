//! Window → AT-SPI application → frame.
//!
//! The extension knows a window's app id, title and pid. The application is
//! the registry child whose bus connection belongs to that pid (matched with
//! `GetConnectionUnixProcessID`, not by Name: the Name is the prgname, which
//! varies). The frame is that application's child with role FRAME.

use std::collections::HashMap;

use super::tree::{CallError, NodeRef, Tree, ROLE_FRAME};
use super::AtspiError;

/// What the extension tells snake about the focused window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowInfo {
    pub window_id: u32,
    pub pid: u32,
    pub app_id: String,
    pub title: String,
}

/// The applications on the registry that belong to `pid`. Usually one; a
/// process with two toolkits connected has two, and their frames are pooled.
///
/// `pids` caches bus name → pid (unique names are never reused on a bus).
/// Only the pid decides: an application whose Name equals the app id but
/// whose connection belongs to another process is never taken, because the
/// action would run in that other process's window (a second instance with
/// accessibility off, a NON_UNIQUE app). `app_id` is only reported in the
/// error. Sandboxed apps whose a11y connection comes through a proxy (so
/// the pid is the proxy's) are therefore not mapped; that needs a proof
/// that the proxy serves this window's process, which is not done.
pub(crate) async fn find_apps<T: Tree>(
    tree: &T,
    pids: &mut HashMap<String, u32>,
    pid: u32,
    app_id: &str,
) -> Result<Vec<NodeRef>, AtspiError> {
    let apps = tree.children(&NodeRef::registry()).await.map_err(bus_err)?;
    let mut found = Vec::new();
    if pid != 0 {
        for app in &apps {
            let app_pid = match pids.get(&app.bus_name) {
                Some(p) => *p,
                None => match tree.pid_of(&app.bus_name).await {
                    Ok(p) => {
                        pids.insert(app.bus_name.clone(), p);
                        p
                    }
                    // The app left between GetChildren and now.
                    Err(CallError::Transport(m)) => return Err(AtspiError::Bus(m)),
                    Err(CallError::Timeout(m)) => return Err(AtspiError::Timeout(m)),
                    Err(_) => continue,
                },
            };
            if app_pid == pid {
                found.push(app.clone());
            }
        }
    }
    if found.is_empty() {
        return Err(AtspiError::NoApp {
            pid,
            app_id: app_id.to_string(),
        });
    }
    Ok(found)
}

/// The frame `find_frame` chose, and whether its Name equals the title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FrameMatch {
    pub frame: NodeRef,
    /// False when the app's only frame was taken although its Name is not
    /// the window's title. The caller uses such a mapping once and does
    /// not cache it: the focused window may be a second window whose frame
    /// is not registered yet, and the next call must look again.
    pub exact: bool,
}

/// The frame for `title` among the applications' children.
///
/// - no frame: `NoFrame` (the app has only dialogs, or is still starting);
/// - one frame whose Name is the title: that frame, `exact`;
/// - one frame with another Name: if another toplevel of the app (a
///   DIALOG, or any non-frame window) has exactly the title, the focused
///   window is that dialog, not a frame: `NoFrame`, so no frame action is
///   offered for it and its keystrokes go to the dialog. Otherwise the
///   frame, not `exact` (titles change, and the extension's title may be a
///   moment old; but the caller does not cache it);
/// - several: the one whose Name equals the title exactly. If none or more
///   than one does, `AmbiguousFrame`: snake never guesses which window
///   an action would run in.
pub(crate) async fn find_frame<T: Tree>(
    tree: &T,
    apps: &[NodeRef],
    title: &str,
) -> Result<FrameMatch, AtspiError> {
    let mut frames = Vec::new();
    let mut others = Vec::new();
    for app in apps {
        let kids = match tree.children(app).await {
            Ok(k) => k,
            Err(CallError::Transport(m)) => return Err(AtspiError::Bus(m)),
            Err(CallError::Timeout(m)) => return Err(AtspiError::Timeout(m)),
            Err(_) => continue,
        };
        for kid in kids {
            match tree.role(&kid).await {
                Ok(ROLE_FRAME) => frames.push(kid),
                Ok(_) => others.push(kid),
                Err(CallError::Transport(m)) => return Err(AtspiError::Bus(m)),
                Err(CallError::Timeout(m)) => return Err(AtspiError::Timeout(m)),
                Err(_) => {}
            }
        }
    }
    let n = frames.len();
    let mut matching = titled(tree, frames.clone(), title).await?;
    match n {
        0 => Err(AtspiError::NoFrame),
        _ if matching.len() == 1 => Ok(FrameMatch {
            frame: matching.pop().unwrap(),
            exact: true,
        }),
        1 if !titled(tree, others, title).await?.is_empty() => Err(AtspiError::NoFrame),
        1 => Ok(FrameMatch {
            frame: frames.pop().unwrap(),
            exact: false,
        }),
        n => Err(AtspiError::AmbiguousFrame {
            title: title.to_string(),
            frames: n,
            title_matches: matching.len(),
        }),
    }
}

/// The nodes whose Name is exactly `title` (none for an empty title).
async fn titled<T: Tree>(
    tree: &T,
    nodes: Vec<NodeRef>,
    title: &str,
) -> Result<Vec<NodeRef>, AtspiError> {
    let mut out = Vec::new();
    if title.is_empty() {
        return Ok(out);
    }
    for node in nodes {
        match tree.name(&node).await {
            Ok(name) if name == title => out.push(node),
            Ok(_) => {}
            Err(CallError::Transport(m)) => return Err(AtspiError::Bus(m)),
            Err(CallError::Timeout(m)) => return Err(AtspiError::Timeout(m)),
            Err(_) => {}
        }
    }
    Ok(out)
}

fn bus_err(e: CallError) -> AtspiError {
    AtspiError::Bus(e.to_string())
}
