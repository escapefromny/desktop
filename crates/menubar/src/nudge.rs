//! Hearing on the bus that something changed, for those who then read
//! everything again.
use std::time::Duration;

use async_channel::{Receiver, Sender};
use zbus::blocking::{fdo::DBusProxy, Connection, MessageIterator};
use zbus::{MatchRule, Message};

/// Changes come in crowds, and one look will do for all of one.
const CROWD: Duration = Duration::from_millis(150);

pub type Nudge = Sender<()>;

/// Hears every signal of `sender` on `bus`. Each is shown to `also` first.
pub fn listen(bus: &Connection, sender: &'static str, also: impl Fn(&Message) + Send + 'static) -> zbus::Result<(Nudge, Receiver<()>)> {
    // One waiting is enough: it means "look again".
    let (nudge, nudged) = async_channel::bounded(1);
    // Listening before returning, so nothing said from now on is missed.
    let heard = MessageIterator::from(bus);
    DBusProxy::new(bus)?.add_match_rule(MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(sender)?.build())?;
    let onward = nudge.clone();
    std::thread::spawn(move || {
        for message in heard {
            let Ok(message) = message else { return };
            also(&message);
            if onward.try_send(()).is_err_and(|e| e.is_closed()) {
                return;
            }
        }
    });
    Ok((nudge, nudged))
}

/// Waits until it is time to look again; false if it never will be.
pub fn wait(nudged: &Receiver<()>) -> bool {
    let more = nudged.recv_blocking().is_ok();
    std::thread::sleep(CROWD);
    more
}
