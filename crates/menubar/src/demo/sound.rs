//! A volume to play with that nobody hears.
use async_channel::Receiver;

use crate::sound::{Output, Sound, Wish};
use crate::log;

/// Does what is wished for to a made-up sound, and tells `tell` of it.
pub fn sound(wishes: Receiver<Wish>, tell: impl Fn(Option<Sound>) -> bool + Send + 'static) {
    let output = |label: &str, now| Output { label: label.into(), sink: label.into(), port: None, now };
    let outputs = vec![output("Speakers", true), output("Headphones", false), output("Living Room TV", false)];
    let mut sound = Sound { level: 0.5, muted: false, outputs };
    std::thread::spawn(move || {
        while tell(Some(sound.clone())) {
            let Ok(wish) = wishes.recv_blocking() else { return };
            log::line(format_args!("wished {wish:?}"));
            sound.foresee(&wish);
        }
    });
}
