use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use pulseaudio::protocol::port_info::{PortAvailable, PortDirection, PortInfo, PortType};
use pulseaudio::protocol::{SubscriptionEvent, SubscriptionEventFacility, SubscriptionEventType};

use super::*;

fn port(name: &str, label: &str, available: PortAvailable) -> PortInfo {
    PortInfo {
        name: CString::new(name).unwrap(),
        port_type: PortType::Unknown,
        description: Some(CString::new(label).unwrap()),
        dir: PortDirection::Input,
        priority: 0,
        available,
        availability_group: None,
    }
}

fn volume(channels: &[u32]) -> ChannelVolume {
    let mut v = ChannelVolume::empty();
    channels.iter().for_each(|c| v.push(Volume::from_u32_clamped(*c)));
    v
}

fn sink(index: u32, name: &str, label: &str, ports: Vec<PortInfo>) -> SinkInfo {
    SinkInfo {
        name: CString::new(name).unwrap(),
        description: Some(CString::new(label).unwrap()),
        ports,
        cvolume: volume(&[32768, 16384]),
        ..SinkInfo::new_dummy(index)
    }
}

fn laptop() -> Vec<SinkInfo> {
    vec![
        sink(1, "pci", "Built-in Audio", vec![
            port("speaker", "Speakers", PortAvailable::Unknown),
            port("jack", "Headphones", PortAvailable::No),
        ]),
        sink(2, "usb", "USB DAC", vec![]),
    ]
}

fn labels(sinks: &[SinkInfo], default: &str) -> Vec<(String, bool)> {
    outputs(sinks, &CString::new(default).unwrap()).into_iter().map(|o| (o.label, o.now)).collect()
}

#[test]
fn lists_what_is_plugged_in() {
    let mut sinks = laptop();
    assert_eq!(labels(&sinks, "pci"), [("Speakers".into(), true), ("USB DAC".into(), false)]);
    sinks[0].ports[1].available = PortAvailable::Yes;
    sinks[0].active_port = 1;
    sinks[1].ports = vec![port("out", "Headphones", PortAvailable::Yes)];
    sinks.push(sink(3, DUMMY, "Dummy Output", vec![]));
    assert_eq!(
        labels(&sinks, "pci"),
        [("Speakers".into(), false), ("Headphones – Built-in Audio".into(), true), ("Headphones – USB DAC".into(), false)]
    );
}

#[test]
fn keeps_the_balance() {
    let raw = |v: &[u32], to| at_level(&shares(&volume(v)), to).channels().iter().map(Volume::as_u32).collect::<Vec<_>>();
    assert_eq!(raw(&[32768, 16384], 1.0), [65536, 32768]);
    assert_eq!(raw(&[0, 0], 0.5), [32768, 32768], "nothing to keep in silence");
    assert_eq!(raw(&[65536], 0.0), [0]);
    assert_eq!(raw(&[65536], 7.0), [65536], "never louder than full");
}

#[test]
fn a_trip_to_silence_and_back_keeps_the_balance() {
    let (_dir, path, state) = start(laptop());
    let mut pulse = Pulse::connect(&path).unwrap();
    let now = || state.lock().unwrap().sinks[0].cvolume;
    for level in [0.01, 0.0, 0.003, 0.5] {
        pulse.grant(&Wish::Level(level)).unwrap();
    }
    assert_eq!(now(), volume(&[32768, 16384]));
    // Someone else changes the balance: theirs counts from then on.
    state.lock().unwrap().sinks[0].cvolume = volume(&[20000, 20000]);
    pulse.grant(&Wish::Level(1.0)).unwrap();
    assert_eq!(now(), volume(&[65536, 65536]));
}

struct Server {
    sinks: Vec<SinkInfo>,
    default: CString,
    /// Connections that asked to hear of changes.
    ears: Vec<UnixStream>,
}

/// A sound server with just the commands the bar uses.
fn serve(state: &Arc<Mutex<Server>>, stream: UnixStream) -> Result<()> {
    let v = pa::MAX_VERSION;
    let mut socket = BufReader::new(stream);
    loop {
        let (n, command) = pa::read_command_message(&mut socket, v)?;
        let mut s = state.lock().unwrap();
        let out = socket.get_mut();
        let named = |s: &Server, name: &Option<CString>| s.sinks.iter().position(|k| Some(&k.name) == name.as_ref());
        match command {
            Command::Auth(_) => pa::write_reply_message(out, n, &AuthReply { version: v, use_memfd: false, use_shm: false }, v)?,
            Command::SetClientName(_) => pa::write_reply_message(out, n, &SetClientNameReply { client_id: 1 }, v)?,
            Command::GetServerInfo => {
                let info = ServerInfo { default_sink_name: Some(s.default.clone()), ..blank() };
                pa::write_reply_message(out, n, &info, v)?;
            }
            Command::GetSinkInfoList => pa::write_reply_message(out, n, &s.sinks, v)?,
            Command::GetSinkInfo(which) => {
                let i = named(&s, &which.name).unwrap();
                pa::write_reply_message(out, n, &s.sinks[i], v)?;
            }
            Command::Subscribe(_) => {
                s.ears.push(out.try_clone()?);
                pa::write_ack_message(out, n)?;
            }
            change => {
                match change {
                    Command::SetSinkVolume(p) => {
                        let i = named(&s, &p.device_name).unwrap();
                        s.sinks[i].cvolume = p.volume;
                    }
                    Command::SetSinkMute(p) => {
                        let i = named(&s, &p.device_name).unwrap();
                        s.sinks[i].muted = p.mute;
                    }
                    Command::SetDefaultSink(name) if named(&s, &Some(name.clone())).is_some() => s.default = name,
                    Command::SetSinkPort(p) => {
                        let i = named(&s, &p.name).unwrap();
                        s.sinks[i].active_port = s.sinks[i].ports.iter().position(|k| k.name == p.port_name).unwrap();
                    }
                    _ => {
                        pa::write_error(out, n, &pa::PulseError::NoEntity)?;
                        continue;
                    }
                }
                pa::write_ack_message(out, n)?;
                tell_ears(&mut s);
            }
        }
    }
}

fn tell_ears(s: &mut Server) {
    let event = SubscriptionEvent {
        event_facility: SubscriptionEventFacility::Sink,
        event_type: SubscriptionEventType::Changed,
        index: Some(1),
    };
    s.ears.retain_mut(|e| pa::write_command_message(e, u32::MAX, &Command::SubscribeEvent(event), pa::MAX_VERSION).is_ok());
}

fn blank() -> ServerInfo {
    ServerInfo {
        server_name: None,
        server_version: None,
        user_name: None,
        host_name: None,
        sample_spec: SinkInfo::new_dummy(0).sample_spec,
        cookie: 0,
        default_sink_name: None,
        default_source_name: None,
        channel_map: pa::ChannelMap::stereo(),
    }
}

fn start(sinks: Vec<SinkInfo>) -> (tempfile::TempDir, PathBuf, Arc<Mutex<Server>>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("native");
    let state = Arc::new(Mutex::new(Server { default: sinks[0].name.clone(), sinks, ears: vec![] }));
    let (listener, shared) = (UnixListener::bind(&path).unwrap(), state.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let state = shared.clone();
            std::thread::spawn(move || serve(&state, stream.unwrap()));
        }
    });
    (dir, path, state)
}

/// Waits for the sound to be as `wanted` says.
fn until(heard: &Receiver<Option<Sound>>, wanted: impl Fn(&Option<Sound>) -> bool) -> Option<Sound> {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(s) = heard.try_recv()
            && wanted(&s) {
                return s;
            }
        assert!(Instant::now() < end, "it never came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn hears_and_makes_changes() {
    let (_dir, path, state) = start(laptop());
    let (tell, heard) = async_channel::unbounded();
    watch(path.clone(), move |s| tell.send_blocking(s).is_ok());
    let first = until(&heard, Option::is_some).unwrap();
    assert_eq!((first.level, first.muted, first.outputs.len()), (0.5, false, 2));

    let (wish, wishes) = async_channel::unbounded();
    let ask = |w| wish.send_blocking(w).unwrap();
    ask(Wish::Mute(true));
    obey(path, wishes);
    until(&heard, |s| s.as_ref().unwrap().muted);
    // As a drag sends them.
    (1..=100u8).for_each(|i| ask(Wish::Level(f32::from(i) / 100.0)));
    let loud = until(&heard, |s| s.as_ref().unwrap().level == 1.0 && !s.as_ref().unwrap().muted).unwrap();
    assert!(!loud.muted, "turning it up unmutes");
    assert_eq!(state.lock().unwrap().sinks[0].cvolume, volume(&[65536, 32768]), "with the balance kept");

    // Refused, and no harm to the next.
    ask(Wish::Output { sink: "gone".into(), port: None });
    ask(Wish::Output { sink: "pci".into(), port: Some("jack".into()) });
    let jack = until(&heard, |s| s.as_ref().unwrap().outputs.iter().any(|o| o.label == "Headphones" && o.now)).unwrap();
    assert_eq!(jack.outputs.len(), 3);
    ask(Wish::Output { sink: "usb".into(), port: None });
    until(&heard, |s| s.as_ref().unwrap().outputs.iter().any(|o| o.label == "USB DAC" && o.now));
}

#[test]
fn without_an_output_there_is_no_sound() {
    let (_dir, path, _state) = start(vec![sink(1, DUMMY, "Dummy Output", vec![])]);
    let (tell, heard) = async_channel::unbounded();
    watch(path, move |s| tell.send_blocking(s).is_ok());
    assert_eq!(until(&heard, |_| true), None);
}

#[test]
fn waits_for_a_server_that_is_not_there_yet() {
    let dir = tempfile::tempdir().unwrap();
    let (tell, heard) = async_channel::unbounded();
    watch(dir.path().join("native"), move |s| tell.send_blocking(s).is_ok());
    assert_eq!(until(&heard, |_| true), None);
}

/// Reads this computer's own sound, and changes nothing. Run by hand.
#[test]
#[ignore = "needs a sound server"]
fn reads_this_computer() {
    let path = pulseaudio::socket_path_from_env().unwrap();
    panic!("{:#?}", Pulse::connect(&path).unwrap().read().unwrap());
}
