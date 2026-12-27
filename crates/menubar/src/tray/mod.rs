//! Tray icons (StatusNotifierItem): which there are, and what they show.
//!
//! Apps put theirs in a registry on the bus. GNOME's AppIndicator extension
//! keeps one, and the bar reads that. When there is none as the bar starts,
//! the bar keeps it (`watcher`). If another one goes away later the bar waits
//! for it to come back: the extension's does whenever the screen is locked,
//! and could not take it back from us.
mod find;
mod grey;
pub mod keep;
pub mod menu;
pub mod picture;
mod theme;
mod watcher;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_channel::Sender;
use zbus::blocking::{fdo::DBusProxy, Connection, MessageIterator};
use zbus::MatchRule;

use crate::log;
use crate::props::{self, get, text, Properties};
use crate::rows::{rows, Source};
use find::Found;
use keep::Keep;
use picture::{Picture, Pixmap};
use theme::Themes;
use watcher::Ours;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const BUS: &str = "org.freedesktop.DBus";
/// How often to look again for an icon that nobody seemed to have, and when.
const TRIES: u32 = 4;
const LATER: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq)]
pub struct TrayItem {
    /// The app's name for it, for one with neither icon nor label.
    pub title: String,
    /// Text beside the icon. Few have any.
    pub label: String,
    pub icon: Option<Arc<Picture>>,
    pub source: Source,
}

/// One entry in the registry, and the connection it is on.
struct Entry {
    name: String,
    owner: String,
    /// None while it does not want to be seen, or cannot be read.
    item: Option<TrayItem>,
}

/// ":1.5/path", or ":1.5@/path" as GNOME's extension writes it.
fn split(name: &str) -> (&str, &str) {
    let (bus, path) = name.find('/').map_or((name, "/StatusNotifierItem"), |i| name.split_at(i));
    (bus.trim_end_matches('@'), path)
}

fn picture(themes: &Themes, p: &Properties, attention: bool) -> Option<Picture> {
    let (name, pixmap) = if attention { ("AttentionIconName", "AttentionIconPixmap") } else { ("IconName", "IconPixmap") };
    let name = text(p, name);
    let file = themes.find(&name, &text(p, "IconThemePath"));
    file.and_then(|f| {
        // As found: a symbolic icon may have been stood in for.
        let symbolic = f.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("-symbolic"));
        Picture::from_file(&f, symbolic)
    })
    .or_else(|| Picture::from_pixmaps(&get::<Vec<Pixmap>>(p, pixmap)?))
}

fn read(bus: &Connection, themes: &Themes, keep: &Keep, name: &str) -> zbus::Result<Option<TrayItem>> {
    let (app, path) = split(name);
    let p = props::all(bus, app, path, ITEM)?;
    let status = text(&p, "Status");
    if status == "Passive" {
        return Ok(None);
    }
    let (id, title) = (text(&p, "Id"), text(&p, "Title"));
    if keep.hidden(&[&id, &title]) {
        return Ok(None);
    }
    let icon = (status == "NeedsAttention").then(|| picture(themes, &p, true)).flatten().or_else(|| picture(themes, &p, false));
    let icon = icon.map(|i| if keep.has(&[&id, &title]) { i } else { i.grey() });
    let title = [title, id].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
    let menu = get::<zbus::zvariant::OwnedObjectPath>(&p, "Menu").map(|m| m.to_string());
    let source = match menu.filter(|m| m != "/" && m != "/NO_DBUSMENU") {
        Some(menu) => Source::Ask(menu::root(app, &menu)),
        None => {
            let (id, open) = menu::open_item(app, path, &title);
            Source::Rows(rows(&id, "", &[open]))
        }
    };
    Ok(Some(TrayItem { title, label: text(&p, "XAyatanaLabel"), icon: icon.map(Arc::new), source }))
}

struct Tray {
    bus: Connection,
    themes: Themes,
    ours: Option<Ours>,
    entries: Vec<Entry>,
    keep: Keep,
    found: Found,
    /// Asks to be told `Again` later, and how often it still may.
    again: Sender<Heard>,
    tries: u32,
}

/// What the tray's thread waits for.
enum Heard {
    Said(zbus::Message),
    /// Which icons keep their colours may have changed.
    Kept,
    /// Look for icons that were not found, once more.
    Again,
}

impl Tray {
    fn entry(&self, name: String) -> Entry {
        let owner = DBusProxy::new(&self.bus).and_then(|b| Ok(b.get_name_owner(split(&name).0.try_into()?)?.to_string()));
        let item = read(&self.bus, &self.themes, &self.keep, &name).unwrap_or_else(|e| {
            log::line(format_args!("reading the tray icon {name} failed: {e}"));
            None
        });
        Entry { name, owner: owner.unwrap_or_default(), item }
    }

    /// Reads the registry again, and those icons in it that are new.
    fn list(&mut self) {
        let host = format!("org.kde.StatusNotifierHost-{}", std::process::id());
        // Not every registry minds who reads it.
        let _ = self.bus.call_method(Some(WATCHER), WATCHER_PATH, Some(WATCHER), "RegisterStatusNotifierHost", &host);
        let names: Vec<String> =
            props::all(&self.bus, WATCHER, WATCHER_PATH, WATCHER).ok().and_then(|p| get(&p, "RegisteredStatusNotifierItems")).unwrap_or_default();
        let (names, lost) = self.found.complete(&self.bus, names);
        if lost && self.tries > 0 {
            // Its app may only be busy, as at login.
            self.tries -= 1;
            let again = self.again.clone();
            std::thread::spawn(move || {
                std::thread::sleep(LATER);
                let _ = again.try_send(Heard::Again);
            });
        }
        let mut old = std::mem::take(&mut self.entries);
        for name in names {
            let known = old.iter().position(|e| e.name == name).map(|i| old.swap_remove(i));
            let entry = known.unwrap_or_else(|| {
                let new = self.entry(name);
                log::line(format_args!("tray icon {}", new.item.as_ref().map_or("not shown", |i| &i.title)));
                new
            });
            self.entries.push(entry);
        }
    }

    /// Something was said. False if it changes nothing here.
    fn hear(&mut self, message: &zbus::Message) -> bool {
        let header = message.header();
        let (Some(from), Some(interface)) = (header.sender(), header.interface()) else { return false };
        if interface == BUS {
            let Ok((name, _, new)) = message.body().deserialize::<(String, String, String)>() else { return false };
            if let Some(ours) = self.ours.as_ref().filter(|_| new.is_empty()) {
                // Whatever that changes is said in its own signal.
                ours.left(&name);
            }
            if new.is_empty() {
                self.found.left(&name);
            }
            if name != WATCHER {
                return false;
            }
            self.tries = TRIES;
            self.list();
        } else if interface == WATCHER {
            self.tries = TRIES;
            self.list();
        } else {
            let said: Vec<String> = self.entries.iter().filter(|e| e.owner == from.as_str()).map(|e| e.name.clone()).collect();
            self.renew(said);
        }
        true
    }

    /// Reads the entries of these names again.
    fn renew(&mut self, names: Vec<String>) {
        for name in names {
            let new = self.entry(name);
            if let Some(e) = self.entries.iter_mut().find(|e| e.name == new.name) {
                *e = new;
            }
        }
    }

    /// Reads which icons keep their colours. False if they are the same.
    fn learn(&mut self, file: &Path) -> bool {
        // One with a mistake in it changes nothing: it may be half written.
        let Some(keep) = Keep::read(file).filter(|k| *k != self.keep) else { return false };
        self.keep = keep;
        self.renew(self.entries.iter().map(|e| e.name.clone()).collect());
        true
    }
}

/// Tells `tell` of the icons now and whenever they change, on a thread of its
/// own, until it returns false. Listens and speaks on two connections: an app
/// that floods one cannot hold up answers on the other. `file` says which
/// icons keep their colours.
pub fn watch(ears: Connection, mouth: Connection, file: PathBuf, tell: impl Fn(Vec<TrayItem>) -> bool + Send + 'static) -> zbus::Result<()> {
    let signal = || MatchRule::builder().msg_type(zbus::message::Type::Signal);
    let owners = || signal().sender(BUS)?.interface(BUS)?.member("NameOwnerChanged");
    let proxy = DBusProxy::new(&ears)?;
    let heard = MessageIterator::from(&ears);
    for rule in [
        signal().interface(ITEM)?.build(),
        signal().interface(WATCHER)?.build(),
        owners()?.arg(0, WATCHER)?.build(),
        // Any name that nobody has any more.
        owners()?.arg(2, "")?.build(),
    ] {
        proxy.add_match_rule(rule)?;
    }
    let ours = Ours::start(&mouth)?;
    if ours.is_some() {
        log::line("keeping the tray's registry");
    }
    let (hear, heard) = {
        let (hear, waiting) = async_channel::unbounded();
        std::thread::spawn({
            let hear = hear.clone();
            move || {
                // An error is the end of the bus, and of the tray with it.
                for message in heard.map_while(Result::ok).filter(|m| m.message_type() == zbus::message::Type::Signal) {
                    if hear.send_blocking(Heard::Said(message)).is_err() {
                        return;
                    }
                }
                hear.close();
            }
        });
        (hear, waiting)
    };
    let again = hear.clone();
    let watcher = keep::watch(&file, move || drop(hear.try_send(Heard::Kept)));
    if let Err(e) = &watcher {
        log::line(format_args!("{} is only read at start: {e}", file.display()));
    }
    std::thread::spawn(move || {
        let _watcher = watcher;
        let keep = Keep::read(&file).unwrap_or_default();
        let mut tray = Tray { bus: mouth, themes: Themes::new(), ours, entries: vec![], keep, found: Found::default(), again, tries: TRIES };
        let mut told: Vec<TrayItem> = vec![];
        tray.list();
        let mut news = true;
        loop {
            if news {
                let items: Vec<TrayItem> = tray.entries.iter().filter_map(|e| e.item.clone()).collect();
                if items != told {
                    if !tell(items.clone()) {
                        return;
                    }
                    told = items;
                }
            }
            news = match heard.recv_blocking() {
                Ok(Heard::Said(message)) => tray.hear(&message),
                Ok(Heard::Kept) => tray.learn(&file),
                Ok(Heard::Again) => {
                    tray.list();
                    true
                }
                Err(_) => return,
            };
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn both_spellings_of_an_entry() {
        assert_eq!(split(":1.5@/org/x"), (":1.5", "/org/x"));
        assert_eq!(split(":1.5/org/x"), (":1.5", "/org/x"));
        assert_eq!(split("org.kde.StatusNotifierItem-1-1"), ("org.kde.StatusNotifierItem-1-1", "/StatusNotifierItem"));
    }
}
