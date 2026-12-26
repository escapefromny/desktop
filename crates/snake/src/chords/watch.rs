//! Following cabbie: its owner (NameOwnerChanged for
//! `com.escapefromny.cabbie`) and its keymap generation (StatusChanged,
//! then Status's `keymap_generation`).
//!
//! StatusChanged also fires on every cabbie focus change, so it only
//! clears the cache when the generation it reads differs from the one
//! known; a Status without a generation (an older cabbie) clears it
//! without MenusChanged. Signals are handled one at a time, in order, so
//! the Status reads cannot overtake each other.

use std::sync::Arc;

use futures_lite::stream::StreamExt;
use zbus::fdo::DBusProxy;
use zbus::message::Type;
use zbus::names::BusName;
use zbus::{MatchRule, MessageStream};

use super::cache::StatusEffect;
use super::client::{self, Generation, CABBIE, CABBIE_IFACE, CABBIE_PATH};
use super::Chords;

fn owner_rule() -> zbus::Result<MatchRule<'static>> {
    Ok(MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.DBus")?
        .interface("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .add_arg(CABBIE)?
        .build())
}

fn status_rule() -> zbus::Result<MatchRule<'static>> {
    Ok(MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(CABBIE_IFACE)?
        .member("StatusChanged")?
        .path(CABBIE_PATH)?
        .build())
}

fn known(g: Generation) -> Option<u64> {
    match g {
        Generation::Known(g) => Some(g),
        Generation::Unknown => None,
    }
}

/// What a signal on the watch says.
enum Event {
    /// cabbie's name has this new owner ("" when it vanished).
    Owner(String),
    /// StatusChanged from this sender.
    Status(String),
}

fn event(msg: &zbus::Message) -> Option<Event> {
    let header = msg.header();
    match header.member()?.as_str() {
        "NameOwnerChanged" => {
            let (name, _old, new): (String, String, String) = msg.body().deserialize().ok()?;
            (name == CABBIE).then_some(Event::Owner(new))
        }
        "StatusChanged" if header.interface()?.as_str() == CABBIE_IFACE => {
            Some(Event::Status(header.sender()?.to_string()))
        }
        _ => None,
    }
}

pub(super) async fn run(chords: Arc<Chords>) {
    let conn = chords.conn.clone();
    let (owners, statuses) = match (owner_rule(), status_rule()) {
        (Ok(o), Ok(s)) => (o, s),
        (Err(e), _) | (_, Err(e)) => return eprintln!("  [chords] bad match rule: {e}"),
    };
    // Subscribed before cabbie's owner is read, so no change is missed.
    let streams = (
        MessageStream::for_match_rule(owners, &conn, Some(16)).await,
        MessageStream::for_match_rule(statuses, &conn, Some(64)).await,
    );
    let (owners, statuses) = match streams {
        (Ok(o), Ok(s)) => (o, s),
        (Err(e), _) | (_, Err(e)) => return eprintln!("  [chords] cannot watch cabbie: {e}"),
    };
    let mut owner = current_owner(&conn).await;
    if owner.is_some() {
        let g = known(client::keymap_generation(&conn).await);
        chords.cache.lock().unwrap().prime(g);
    }
    println!("  [chords] watching cabbie (owner {owner:?})");
    let mut signals = owners.or(statuses);
    while let Some(msg) = signals.next().await {
        let Ok(msg) = msg else { continue };
        match event(&msg) {
            Some(Event::Owner(new)) => {
                owner = (!new.is_empty()).then_some(new);
                println!("  [chords] cabbie's owner is now {owner:?}: chords cleared");
                chords.cache.lock().unwrap().owner_changed();
                chords.menus_changed().await;
                if owner.is_some() {
                    let g = known(client::keymap_generation(&conn).await);
                    chords.cache.lock().unwrap().prime(g);
                }
            }
            // Only the owner's own StatusChanged counts.
            Some(Event::Status(sender)) if owner.as_deref() == Some(sender.as_str()) => {
                let g = known(client::keymap_generation(&conn).await);
                let effect = chords.cache.lock().unwrap().status(g);
                match effect {
                    StatusEffect::Same => {}
                    StatusEffect::Cleared => println!(
                        "  [chords] cabbie's Status has no keymap generation: chords cleared"
                    ),
                    StatusEffect::Changed => {
                        println!(
                            "  [chords] cabbie's keymap generation is now {g:?}: chords cleared"
                        );
                        chords.menus_changed().await;
                    }
                }
            }
            _ => {}
        }
    }
}

/// The unique name that owns cabbie's name now, if any.
async fn current_owner(conn: &zbus::Connection) -> Option<String> {
    let proxy = DBusProxy::new(conn).await.ok()?;
    let name = BusName::try_from(CABBIE).ok()?;
    let owner = crate::app_call::within(client::CALL_TIMEOUT, proxy.get_name_owner(name)).await?;
    owner.ok().map(|o| o.to_string())
}
