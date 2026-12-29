//! What the bar's menus show, decided before anything is measured or drawn.
use efnyui::menu::field::Secret;
use efnyui::menu::rows::Acts;
pub use efnyui::menu::rows::Mark;

use crate::head::Head;
use crate::host::{Facts, WindowAct};
use crate::keys;
use crate::sound::Wish;
use crate::track::Art;
use crate::system;
use crate::bluetooth;
use crate::wifi;
use crate::wire::{Item, Kind};

/// What choosing a row does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// snake runs it. `menu` is the submenu that offered it.
    Daemon { menu: String, id: String, action: String },
    Url(String),
    Exec(String),
    System(system::Item),
    PowerMode(String),
    Sound(Wish),
    Wifi(wifi::Wish),
    Bluetooth(bluetooth::Wish),
    /// Done to the window whose menus these are.
    Window(WindowAct),
    /// A GTK accelerator, pressed in that window.
    Keys(String),
    /// Opens a field for the password of a network, of `least` letters or more.
    AskPassword { ssid: Vec<u8>, least: usize },
}

pub type Row = efnyui::menu::rows::Row<Act>;
pub type Source = efnyui::menu::rows::Source<Act>;

impl Acts for Act {
    type Head = Head;
    type Art = Art;

    fn asks(&self) -> Option<usize> {
        if let Act::AskPassword { least, .. } = self { Some(*least) } else { None }
    }

    fn answered(&self, password: Secret) -> Act {
        match self {
            Act::AskPassword { ssid, .. } => Act::Wifi(wifi::Wish::Join { ssid: ssid.clone(), password: Some(password) }),
            other => other.clone(),
        }
    }
}

/// The app whose menu it is.
#[derive(Clone, Copy, Debug)]
pub struct App<'a> {
    pub name: &'a str,
    /// None without a shell to ask, and then what it is needed for is dimmed.
    pub hosted: Option<Hosted<'a>>,
}

/// How the app's window is, if it is known.
pub type Hosted<'a> = Option<&'a Facts>;

impl<'a> From<&'a str> for App<'a> {
    fn from(name: &'a str) -> App<'a> {
        App { name, hosted: None }
    }
}

fn act(menu: &str, app: App<'_>, item: &Item) -> Option<Act> {
    if !item.enabled {
        None
    } else if !item.action.is_empty() {
        Some(Act::Daemon { menu: menu.into(), id: item.id.clone(), action: item.action.clone() })
    } else if !item.url.is_empty() {
        Some(Act::Url(item.url.clone()))
    } else if !item.exec.is_empty() {
        Some(Act::Exec(item.exec.clone()))
    } else {
        // Run by its keystroke, which only the shell can press.
        (app.hosted.is_some() && !item.accel.is_empty()).then(|| Act::Keys(item.accel.clone()))
    }
}

/// Items the shell runs on windows: dimmed without one.
fn builtin(item: &Item, app: App<'_>) -> Vec<Row> {
    let row = |label: &str, on: bool, act| Row::Item {
        label: label.into(),
        keys: String::new(),
        mark: if on { Mark::Check } else { Mark::None },
        act: app.hosted.map(|_| Act::Window(act)),
    };
    let named = |otherwise: &str, on, act| vec![row(if item.label.is_empty() { otherwise } else { &item.label }, on, act)];
    // Not known, although there is a shell to ask: there is no window.
    let facts = match app.hosted {
        Some(None) => None,
        Some(Some(facts)) => Some(facts.clone()),
        None => Some(Facts::default()),
    };
    match (item.builtin.as_str(), facts) {
        ("hide-app", _) => named(&format!("Hide {}", app.name), false, WindowAct::HideApp),
        ("hide-others", _) => named("Hide Others", false, WindowAct::HideOthers),
        ("show-all", _) => named("Show All", false, WindowAct::ShowAll),
        ("quit-app", _) => named("Quit", false, WindowAct::QuitApp),
        ("fullscreen", Some(f)) => named("Fullscreen", f.fullscreen, WindowAct::ToggleFullscreen),
        ("close-window", Some(_)) => named("Close Window", false, WindowAct::CloseWindow),
        ("window-management", Some(f)) => {
            let mut rows = vec![
                Row::Separator,
                row("Minimize", false, WindowAct::Minimize),
                row(if f.maximized { "Restore" } else { "Maximize" }, false, WindowAct::ToggleMaximize),
                Row::Separator,
                row("Always on Top", f.above, WindowAct::ToggleAbove),
                row("On All Workspaces", f.sticky, WindowAct::ToggleSticky),
            ];
            // Where it is already is checked, and cannot be chosen.
            let places = |title: &str, one: &str, count: u32, now: i64, act: fn(u32) -> WindowAct| {
                let rows = (0..count).map(|i| {
                    let here = i64::from(i) == now;
                    let act = (!here).then(|| Act::Window(act(i)));
                    Row::Item { label: format!("{one} {}", i + 1), keys: String::new(), mark: if here { Mark::Check } else { Mark::None }, act }
                });
                Row::Submenu { label: title.into(), source: Source::Rows(rows.collect()) }
            };
            if let Some(now) = f.workspace_index.filter(|_| f.workspace_count > 1) {
                rows.push(places("Move to Workspace", "Workspace", f.workspace_count, now.into(), |index| WindowAct::Workspace { index }));
            }
            if f.monitor_count > 1 {
                rows.push(places("Move to Monitor", "Monitor", f.monitor_count, f.monitor_index, |index| WindowAct::Monitor { index }));
            }
            rows
        }
        _ => vec![],
    }
}

/// Drops separators that lead, trail or double.
fn tidy(rows: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    for row in rows {
        if row != Row::Separator || out.last().is_some_and(|r| *r != Row::Separator) {
            out.push(row);
        }
    }
    if out.last() == Some(&Row::Separator) {
        out.pop();
    }
    out
}

/// The rows of submenu `menu` of the app named `app`.
pub fn rows<'a>(menu: &str, app: impl Into<App<'a>>, items: &[Item]) -> Vec<Row> {
    let app = app.into();
    tidy(items.iter().flat_map(|item| match item.kind {
        Kind::Separator => vec![Row::Separator],
        Kind::Builtin => builtin(item, app),
        Kind::Submenu if !item.enabled || (item.children.is_empty() && item.submenu_id.is_empty()) => vec![Row::note(&item.label)],
        Kind::Submenu => vec![Row::Submenu { label: item.label.clone(), source: source(menu, app, item) }],
        Kind::Item => vec![Row::Item {
            label: item.label.clone(),
            keys: keys::shown(item),
            mark: match item.toggle_type.as_str() {
                "checkmark" if item.toggle_state => Mark::Check,
                "radio" if item.toggle_state => Mark::Dot,
                _ => Mark::None,
            },
            act: act(menu, app, item),
        }],
    }).collect())
}

/// Children sent along belong to the menu they came in.
pub fn source<'a>(menu: &str, app: impl Into<App<'a>>, item: &Item) -> Source {
    let app = app.into();
    if item.children.is_empty() {
        Source::Ask(item.submenu_id.clone())
    } else {
        Source::Rows(rows(menu, app, &item.children))
    }
}

#[cfg(test)]
mod tests;
