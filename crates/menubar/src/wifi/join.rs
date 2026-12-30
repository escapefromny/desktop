//! Joins a network, and finds out how that went.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::view::{self, Objects, Saved, Settings, ACTIVE, DEVICE, NM, ROOT, SAVED};
use super::Lock;
use efnyui::menu::field::Secret;
use crate::props::{self, get};

const PATIENCE: Duration = Duration::from_secs(45);
/// Wrong passwords show only for a moment, before NetworkManager gives up.
const LOOK: Duration = Duration::from_millis(50);

/// How it ended, if not well.
#[derive(Debug, PartialEq)]
pub enum Failed {
    /// To tell whoever wanted it.
    Because(&'static str),
    /// Something else was wished for meanwhile.
    Dropped,
}

const NO: Failed = Failed::Because("Couldn’t Join");
const WRONG: Failed = Failed::Because("Wrong Password");

/// What was set going, and the saved connection if that was made for it.
struct Going {
    active: OwnedObjectPath,
    made: Option<OwnedObjectPath>,
}

fn value(v: impl Into<Value<'static>>) -> zbus::Result<OwnedValue> {
    Ok(v.into().try_into()?)
}

fn security(password: &Secret, sae: bool) -> zbus::Result<HashMap<String, OwnedValue>> {
    let way = if sae { "sae" } else { "wpa-psk" };
    Ok(HashMap::from([("key-mgmt".into(), value(way)?), ("psk".into(), value(password.0.clone())?)]))
}

fn activate(bus: &Connection, saved: &OwnedObjectPath, card: &OwnedObjectPath, point: &OwnedObjectPath) -> zbus::Result<OwnedObjectPath> {
    bus.call_method(Some(NM), ROOT, Some(NM), "ActivateConnection", &(saved, card, point))?.body().deserialize()
}

fn start(bus: &Connection, objects: &Objects, saved: &Saved, ssid: &[u8], password: Option<&Secret>) -> zbus::Result<Option<Going>> {
    let (Some((card, _)), Some((point, lock))) = (view::card(objects), view::point(objects, ssid)) else { return Ok(None) };
    let sae = lock == Lock::Password { sae: true };
    if let Some(known) = saved.of(ssid) {
        if let Some(password) = password {
            // The rest of its settings stay as they are.
            let mut settings: Settings = view::settings(bus, known)?;
            settings.entry("802-11-wireless-security".into()).or_default().extend(security(password, sae)?);
            bus.call_method(Some(NM), known, Some(SAVED), "Update", &(settings,))?;
        }
        return Ok(Some(Going { active: activate(bus, known, card, point)?, made: None }));
    }
    // NetworkManager works out the rest from the access point.
    let mut settings = Settings::new();
    if let Some(password) = password {
        settings.insert("802-11-wireless-security".into(), security(password, sae)?);
    }
    let reply = bus.call_method(Some(NM), ROOT, Some(NM), "AddAndActivateConnection", &(settings, card, point))?;
    let (made, active): (OwnedObjectPath, OwnedObjectPath) = reply.body().deserialize()?;
    Ok(Some(Going { active, made: Some(made) }))
}

/// Waits until `active` is up or has failed.
fn wait(bus: &Connection, card: &OwnedObjectPath, active: &OwnedObjectPath, wanted: &impl Fn() -> bool) -> Result<(), Failed> {
    const NEEDS_PASSWORD: u32 = 60;
    // The device's reasons: no secrets, and dropped by the other side, which
    // is what a wrong password looks like from here.
    const NO_SECRETS: u32 = 7;
    const DROPPED: u32 = 8;
    const GONE: u32 = 53;
    let end = Instant::now() + PATIENCE;
    let mut last = 0;
    while Instant::now() < end {
        if !wanted() {
            return Err(Failed::Dropped);
        }
        let state = props::all(bus, NM, active.as_str(), ACTIVE).ok().and_then(|p| get::<u32>(&p, "State"));
        if state == Some(2) {
            return Ok(());
        }
        let device = props::all(bus, NM, card.as_str(), DEVICE).unwrap_or_default();
        let ours = get::<OwnedObjectPath>(&device, "ActiveConnection").as_ref() == Some(active);
        if let Some((state, reason)) = get::<(u32, u32)>(&device, "StateReason") {
            if ours && state == NEEDS_PASSWORD && reason == DROPPED {
                return Err(WRONG);
            }
            if reason != 0 {
                last = reason;
            }
        }
        // Over, or already forgotten.
        if matches!(state, None | Some(4)) {
            return Err(match last {
                NO_SECRETS => WRONG,
                GONE => Failed::Because("Out of Reach"),
                _ => NO,
            });
        }
        std::thread::sleep(LOOK);
    }
    Err(NO)
}

/// Whether NetworkManager says that `saved` has never been up. It stamps a
/// saved connection the moment it comes up, so this holds however briefly that
/// was. With no answer it is not said: a password that works is worse to lose
/// than one that does not is to keep.
fn never_up(bus: &Connection, saved: &OwnedObjectPath) -> bool {
    view::settings(bus, saved).is_ok_and(|s| s.get("connection").and_then(|c| get::<u64>(c, "timestamp")).unwrap_or(0) == 0)
}

/// Joins `ssid`, for as long as `wanted` says so. What it saved for a network
/// that never came up is removed again.
pub fn join(bus: &Connection, ssid: &[u8], password: Option<&Secret>, wanted: impl Fn() -> bool) -> zbus::Result<Result<(), Failed>> {
    let objects = view::objects(bus)?;
    let mut saved = Saved::default();
    saved.learn(bus, &objects);
    let Some(going) = start(bus, &objects, &saved, ssid, password)? else { return Ok(Err(Failed::Because("Out of Reach"))) };
    let Some((card, _)) = view::card(&objects) else { return Ok(Err(NO)) };
    let result = wait(bus, card, &going.active, &wanted);
    if result.is_err() {
        if result != Err(Failed::Dropped) {
            // Or it would go on asking for a password elsewhere.
            let _ = bus.call_method(Some(NM), ROOT, Some(NM), "DeactivateConnection", &going.active);
        }
        if let Some(made) = going.made.filter(|made| never_up(bus, made)) {
            let _ = bus.call_method(Some(NM), &made, Some(SAVED), "Delete", &());
        }
    }
    Ok(result)
}
