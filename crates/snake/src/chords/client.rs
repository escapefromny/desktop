//! The calls snake makes to cabbie: DisplayChords and Status, both sent
//! with NO_AUTO_START (with no owner the bus answers ServiceUnknown
//! rather than starting cabbie) and bounded, like the a11y bus's
//! GetAddress (review FX-1).

use std::collections::HashMap;
use std::time::Duration;

use zbus::proxy::MethodFlags;
use zbus::zvariant::OwnedValue;
use zbus::Connection;

use crate::app_call::within;

use super::cache::{App, Outcome};

pub(crate) const CABBIE: &str = "com.escapefromny.cabbie";
pub(crate) const CABBIE_PATH: &str = "/com/escapefromny/cabbie";
pub(crate) const CABBIE_IFACE: &str = "com.escapefromny.cabbie1";

/// How long a DisplayChords or Status call may take. cabbie is a local
/// daemon that answers from memory; a reply within this is still worth
/// showing, and a lookup this old ends as a failure (raw accelerators).
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_secs(2);

/// What a Status read gave.
#[derive(Debug, PartialEq)]
pub(crate) enum Generation {
    Known(u64),
    /// Status answered without `keymap_generation` (an older cabbie), or
    /// did not answer.
    Unknown,
}

async fn proxy(conn: &Connection) -> zbus::Result<zbus::Proxy<'static>> {
    zbus::proxy::Builder::<zbus::Proxy>::new(conn)
        .destination(CABBIE)?
        .path(CABBIE_PATH)?
        .interface(CABBIE_IFACE)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
}

/// DisplayChords(app_id, wm_class, accels) for `app`.
pub(crate) async fn display_chords(conn: &Connection, app: &App, accels: &[String]) -> Outcome {
    let call = async {
        let proxy = proxy(conn).await?;
        let body = (app.app_id.as_str(), app.wm_class.as_str(), accels);
        proxy
            .call_with_flags::<_, _, Vec<String>>(
                "DisplayChords",
                MethodFlags::NoAutoStart.into(),
                &body,
            )
            .await
    };
    match within(CALL_TIMEOUT, call).await {
        None => {
            println!("  [chords] cabbie did not answer DisplayChords within {CALL_TIMEOUT:?}");
            Outcome::Failed
        }
        Some(Ok(Some(chords))) if chords.len() == accels.len() => Outcome::Chords(chords),
        Some(Ok(reply)) => {
            println!(
                "  [chords] DisplayChords gave {:?} for {} accelerators",
                reply.map(|r| r.len()),
                accels.len()
            );
            Outcome::Failed
        }
        Some(Err(e)) if unknown_method(&e) => {
            println!("  [chords] cabbie has no DisplayChords: {e}");
            Outcome::UnknownMethod
        }
        Some(Err(e)) => {
            println!("  [chords] DisplayChords failed: {e}");
            Outcome::Failed
        }
    }
}

/// Whether `e` says the owner does not have the method (an older cabbie).
pub(crate) fn unknown_method(e: &zbus::Error) -> bool {
    match e {
        zbus::Error::MethodError(name, _, _) => {
            matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.UnknownMethod"
                    | "org.freedesktop.DBus.Error.UnknownInterface"
            )
        }
        zbus::Error::FDO(e) => matches!(
            **e,
            zbus::fdo::Error::UnknownMethod(_) | zbus::fdo::Error::UnknownInterface(_)
        ),
        _ => false,
    }
}

/// cabbie's `keymap_generation`, from Status.
pub(crate) async fn keymap_generation(conn: &Connection) -> Generation {
    let call = async {
        let proxy = proxy(conn).await?;
        proxy
            .call_with_flags::<_, _, HashMap<String, OwnedValue>>(
                "Status",
                MethodFlags::NoAutoStart.into(),
                &(),
            )
            .await
    };
    match within(CALL_TIMEOUT, call).await {
        Some(Ok(Some(status))) => generation_of(&status),
        Some(Err(e)) => {
            println!("  [chords] Status failed: {e}");
            Generation::Unknown
        }
        _ => Generation::Unknown,
    }
}

/// The `keymap_generation` (t) in a Status dictionary.
pub(crate) fn generation_of(status: &HashMap<String, OwnedValue>) -> Generation {
    status
        .get("keymap_generation")
        .and_then(|v| u64::try_from(v).ok())
        .map_or(Generation::Unknown, Generation::Known)
}

#[cfg(test)]
mod tests {
    use zbus::zvariant::Value;

    use super::*;

    fn ov<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
        OwnedValue::try_from(v.into()).unwrap()
    }

    #[test]
    fn the_generation_is_a_u64_named_keymap_generation() {
        let status = HashMap::from([
            ("keymap_generation".to_string(), ov(7u64)),
            ("enabled".to_string(), ov(true)),
        ]);
        assert_eq!(generation_of(&status), Generation::Known(7));
        assert_eq!(generation_of(&HashMap::new()), Generation::Unknown);
        let wrong = HashMap::from([("keymap_generation".to_string(), ov("7"))]);
        assert_eq!(generation_of(&wrong), Generation::Unknown);
        let signed = HashMap::from([("keymap_generation".to_string(), ov(7i32))]);
        assert_eq!(generation_of(&signed), Generation::Unknown);
    }

    #[test]
    fn unknown_method_and_interface_mean_an_older_cabbie() {
        let named = |name: &str| {
            zbus::Error::MethodError(
                zbus::names::OwnedErrorName::try_from(name).unwrap(),
                None,
                zbus::message::Message::method_call("/", "X")
                    .unwrap()
                    .build(&())
                    .unwrap(),
            )
        };
        assert!(unknown_method(&named(
            "org.freedesktop.DBus.Error.UnknownMethod"
        )));
        assert!(unknown_method(&named(
            "org.freedesktop.DBus.Error.UnknownInterface"
        )));
        assert!(!unknown_method(&named(
            "org.freedesktop.DBus.Error.ServiceUnknown"
        )));
        assert!(!unknown_method(&named("org.freedesktop.DBus.Error.Failed")));
        assert!(unknown_method(&zbus::Error::FDO(Box::new(
            zbus::fdo::Error::UnknownMethod("x".into())
        ))));
        assert!(!unknown_method(&zbus::Error::FDO(Box::new(
            zbus::fdo::Error::ServiceUnknown("x".into())
        ))));
        assert!(!unknown_method(&zbus::Error::InvalidReply));
    }

    #[test]
    fn every_call_to_cabbie_is_sent_without_auto_start() {
        let src: String = include_str!("client.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        // Every call goes through call_with_flags with NoAutoStart, and no
        // plain call is made.
        assert_eq!(src.matches(".call_with_flags::<").count(), 2);
        assert_eq!(src.matches("MethodFlags::NoAutoStart.into()").count(), 2);
        assert!(
            !src.contains(".call(")
                && !src.contains(".call_method(")
                && !src.contains(".call_noreply(")
        );
    }
}
