//! Talks to the sound server in PulseAudio's protocol, which PipeWire speaks
//! too. One connection hears that something changed, another reads what, and
//! a third makes changes, so that none has to sort out another's answers.
use std::ffi::CString;
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_channel::Receiver;
use pulseaudio::protocol::{
    self as pa, AuthParams, AuthReply, ChannelVolume, Command, GetSinkInfo, ProtocolError, ServerInfo, SetClientNameReply,
    SetDeviceMuteParams, SetDeviceVolumeParams, SetPortParams, SinkInfo, SubscriptionMask, Volume,
};

use super::{Output, Sound, Wish};
use crate::log;
use crate::queue::latest;

type Result<T> = std::result::Result<T, ProtocolError>;

/// How long an answer may take, and to wait before connecting again.
const PATIENCE: Duration = Duration::from_secs(5);
const AGAIN: Duration = Duration::from_secs(2);
/// What there is when there is no output at all.
const DUMMY: &str = "auto_null";

struct Pulse {
    socket: BufReader<UnixStream>,
    version: u16,
    number: u32,
    balance: Option<Balance>,
}

impl Pulse {
    fn connect(path: &Path) -> Result<Pulse> {
        let socket = UnixStream::connect(path)?;
        socket.set_read_timeout(Some(PATIENCE))?;
        socket.set_write_timeout(Some(PATIENCE))?;
        let mut pulse = Pulse { socket: BufReader::new(socket), version: pa::MAX_VERSION, number: 0, balance: None };
        let cookie = pulseaudio::cookie_path_from_env().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        let hello = AuthParams { version: pa::MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
        let reply: AuthReply = pulse.ask(&Command::Auth(hello))?;
        pulse.version = reply.version.min(pa::MAX_VERSION);
        let mut props = pa::Props::new();
        props.set(pa::Prop::ApplicationName, c"EscapeFromNY menu bar");
        let _: SetClientNameReply = pulse.ask(&Command::SetClientName(props))?;
        Ok(pulse)
    }

    fn send(&mut self, command: &Command) -> Result<()> {
        self.number = self.number.wrapping_add(1);
        pa::write_command_message(self.socket.get_mut(), self.number, command, self.version)
    }

    fn ask<T: pa::CommandReply>(&mut self, command: &Command) -> Result<T> {
        self.send(command)?;
        pa::read_reply_message::<T>(&mut self.socket, self.version).map(|r| r.1)
    }

    /// For commands that are only answered with "done".
    fn tell(&mut self, command: &Command) -> Result<()> {
        self.send(command)?;
        pa::read_ack_message(&mut self.socket).map(drop)
    }

    fn default_sink(&mut self) -> Result<Option<CString>> {
        Ok(self.ask::<ServerInfo>(&Command::GetServerInfo)?.default_sink_name)
    }

    fn read(&mut self) -> Result<Option<Sound>> {
        let name = self.default_sink()?;
        let sinks: Vec<SinkInfo> = self.ask(&Command::GetSinkInfoList)?;
        let Some(sink) = sinks.iter().find(|s| Some(&s.name) == name.as_ref() && s.name.to_bytes() != DUMMY.as_bytes()) else {
            return Ok(None);
        };
        Ok(Some(Sound { level: level(&sink.cvolume), muted: sink.muted, outputs: outputs(&sinks, &sink.name) }))
    }

    fn grant(&mut self, wish: &Wish) -> Result<()> {
        if let Wish::Output { sink, port } = wish {
            let (sink, port) = (cstring(sink)?, port.as_deref().map(cstring).transpose()?);
            if let Some(port_name) = port {
                self.tell(&Command::SetSinkPort(SetPortParams { index: None, name: Some(sink.clone()), port_name }))?;
            }
            return self.tell(&Command::SetDefaultSink(sink));
        }
        let Some(name) = self.default_sink()? else { return Ok(()) };
        let mute = |mute| Command::SetSinkMute(SetDeviceMuteParams { device_index: None, device_name: Some(name.clone()), mute });
        match wish {
            Wish::Level(to) => {
                let sink: SinkInfo = self.ask(&Command::GetSinkInfo(GetSinkInfo { index: None, name: Some(name.clone()) }))?;
                // Unless someone else has turned it since.
                let known = self.balance.take().filter(|b| b.sink == name && b.set == sink.cvolume);
                let shares = known.map_or_else(|| shares(&sink.cvolume), |b| b.shares);
                let volume = at_level(&shares, *to);
                self.tell(&Command::SetSinkVolume(SetDeviceVolumeParams { device_index: None, device_name: Some(name.clone()), volume }))?;
                self.balance = Some(Balance { sink: name.clone(), set: volume, shares });
                if sink.muted { self.tell(&mute(false)) } else { Ok(()) }
            }
            Wish::Mute(on) => self.tell(&mute(*on)),
            Wish::Output { .. } => Ok(()),
        }
    }
}

fn cstring(text: &str) -> Result<CString> {
    CString::new(text).map_err(|_| ProtocolError::Invalid("a name with a zero in it".into()))
}

#[allow(clippy::cast_precision_loss)]
fn loudest(volume: &ChannelVolume) -> f32 {
    volume.channels().iter().map(Volume::as_u32).max().unwrap_or(0) as f32
}

#[allow(clippy::cast_precision_loss)]
fn level(volume: &ChannelVolume) -> f32 {
    loudest(volume) / Volume::NORM.as_u32() as f32
}

/// How loud each channel is against the loudest.
#[allow(clippy::cast_precision_loss)]
fn shares(volume: &ChannelVolume) -> Vec<f32> {
    let most = loudest(volume);
    // In silence there is no telling, so all alike.
    volume.channels().iter().map(|v| if most > 0.0 { v.as_u32() as f32 / most } else { 1.0 }).collect()
}

/// The loudest channel at `to`, and the others by their share.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn at_level(shares: &[f32], to: f32) -> ChannelVolume {
    let goal = to.clamp(0.0, 1.0) * Volume::NORM.as_u32() as f32;
    let mut out = ChannelVolume::empty();
    shares.iter().for_each(|share| out.push(Volume::from_u32_clamped((goal * share).round() as u32)));
    out
}

/// The balance as it was before the bar turned the volume. Working it out
/// anew from what the bar set would lose a little each time, and all of it
/// at silence.
struct Balance {
    sink: CString,
    set: ChannelVolume,
    shares: Vec<f32>,
}

/// Every socket that has something plugged in, of every device.
fn outputs(sinks: &[SinkInfo], default: &CString) -> Vec<Output> {
    let text = |c: &CString| c.to_string_lossy().into_owned();
    let mut found = vec![];
    for sink in sinks.iter().filter(|s| s.name.to_bytes() != DUMMY.as_bytes()) {
        let device = sink.description.as_ref().map_or_else(|| text(&sink.name), text);
        let before = found.len();
        for (i, port) in sink.ports.iter().enumerate() {
            let active = i == sink.active_port;
            // The one in use counts even if its plug says otherwise.
            if port.available == pa::port_info::PortAvailable::No && !active {
                continue;
            }
            let label = port.description.as_ref().map_or_else(|| text(&port.name), text);
            let output = Output { label, sink: text(&sink.name), port: Some(text(&port.name)), now: active && sink.name == *default };
            found.push((output, device.clone()));
        }
        if found.len() == before {
            found.push((Output { label: device.clone(), sink: text(&sink.name), port: None, now: sink.name == *default }, device));
        }
    }
    let labels: Vec<String> = found.iter().map(|(o, _)| o.label.clone()).collect();
    found.into_iter().map(|(mut o, device)| {
        // Two "Headphones" are told apart by what they are plugged into.
        if labels.iter().filter(|l| **l == o.label).count() > 1 && o.label != device {
            o.label = format!("{} – {device}", o.label);
        }
        o
    }).collect()
}

/// Reads and tells until the server goes away or `tell` returns false, which
/// is Ok.
fn follow(path: &Path, tell: &impl Fn(Option<Sound>) -> bool) -> Result<()> {
    let (mut ears, mut eyes) = (Pulse::connect(path)?, Pulse::connect(path)?);
    ears.tell(&Command::Subscribe(SubscriptionMask::SINK | SubscriptionMask::SERVER | SubscriptionMask::CARD))?;
    // It may be long until something changes.
    ears.socket.get_ref().set_read_timeout(None)?;
    let mut last = None;
    loop {
        let sound = eyes.read()?;
        if last.as_ref() != Some(&sound) {
            if !tell(sound.clone()) {
                return Ok(());
            }
            last = Some(sound);
        }
        pa::read_command_message(&mut ears.socket, ears.version)?;
    }
}

/// Tells `tell` of the sound now and whenever it changes, on a thread of its
/// own, until it returns false. None: there is no output, or no server.
pub fn watch(path: PathBuf, tell: impl Fn(Option<Sound>) -> bool + Send + 'static) {
    std::thread::spawn(move || {
        let mut said = String::new();
        while let Err(e) = follow(&path, &tell) {
            // Once, not every time it is tried again.
            let e = e.to_string();
            if e != said {
                log::line(format_args!("no sound server: {e}"));
                said = e;
            }
            if !tell(None) {
                return;
            }
            std::thread::sleep(AGAIN);
        }
    });
}

/// Makes the changes wished for, on a thread of its own.
pub fn obey(path: PathBuf, wishes: Receiver<Wish>) {
    std::thread::spawn(move || {
        let mut pulse: Option<Pulse> = None;
        while let Ok(wish) = wishes.recv_blocking() {
            // A dragged slider: only where it is now matters.
            let wish = latest(wish, &wishes, |w| matches!(w, Wish::Level(_)));
            // The server may have been restarted since the last one.
            for fresh in [pulse.is_none(), true] {
                if fresh {
                    pulse = Pulse::connect(&path).inspect_err(|e| log::line(format_args!("no sound server: {e}"))).ok();
                }
                match pulse.as_mut().map(|p| p.grant(&wish)) {
                    // It said no, and would again.
                    Some(Err(ProtocolError::ServerError(e))) => log::line(format_args!("the sound server refused {wish:?}: {e:?}")),
                    Some(Err(e)) => {
                        log::line(format_args!("{wish:?} failed: {e}"));
                        pulse = None;
                        continue;
                    }
                    _ => {}
                }
                break;
            }
        }
    });
}

#[cfg(test)]
#[path = "pulse_tests.rs"]
mod tests;
