//! snake's bus names, with real snake processes on a private dbus-daemon:
//! it claims both, never takes them from another owner, never gives them
//! up to one, and exits with status 69 when one is already taken.

mod bus_support;

use std::time::Duration;

use bus_support::*;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

const EXIT_NAME_TAKEN: i32 = 69;

#[test]
fn snake_owns_both_names_on_one_connection() {
    let bus = Bus::new("both");
    let _snake = bus.snake();
    let owner = bus.wait_owned(SNAKE);
    assert_eq!(bus.owner(REGISTRAR), Some(owner));
}

#[test]
fn a_second_snake_exits_69_naming_the_registrar_and_the_first_keeps_both_names() {
    let bus = Bus::new("second");
    let _first = bus.snake();
    let owner = bus.wait_owned(SNAKE);

    let mut second = bus.snake();
    let status = second
        .wait_exit(Duration::from_secs(10))
        .expect("the second snake must exit");
    let err = second.stderr();
    assert_eq!(status.code(), Some(EXIT_NAME_TAKEN), "{err}");
    // The Registrar is claimed first, so it is the name reported taken.
    assert!(
        err.contains(&format!("{REGISTRAR} is already owned")),
        "{err}"
    );

    assert_eq!(bus.owner(SNAKE), Some(owner.clone()));
    assert_eq!(bus.owner(REGISTRAR), Some(owner));
}

#[test]
fn a_foreign_registrar_stops_snake_without_its_own_name() {
    let bus = Bus::new("foreign");
    let other = bus.connect();
    let reply = other
        .request_name_with_flags(REGISTRAR, RequestNameFlags::DoNotQueue.into())
        .unwrap();
    assert_eq!(reply, RequestNameReply::PrimaryOwner);
    let other_name = other.unique_name().unwrap().to_string();

    let mut snake = bus.snake();
    let status = snake
        .wait_exit(Duration::from_secs(10))
        .expect("snake must exit");
    let err = snake.stderr();
    assert_eq!(status.code(), Some(EXIT_NAME_TAKEN), "{err}");
    assert!(
        err.contains(&format!("{REGISTRAR} is already owned")),
        "{err}"
    );
    assert_eq!(
        bus.owner(SNAKE),
        None,
        "snake must not keep its name without the Registrar"
    );
    assert_eq!(bus.owner(REGISTRAR), Some(other_name));
}

#[test]
fn snake_does_not_take_a_name_whose_owner_allows_replacement() {
    // Another registrar that lets itself be replaced must still keep the
    // name: snake never asks to replace anyone.
    let bus = Bus::new("replaceable");
    let other = bus.connect();
    let reply = other
        .request_name_with_flags(
            REGISTRAR,
            RequestNameFlags::AllowReplacement | RequestNameFlags::DoNotQueue,
        )
        .unwrap();
    assert_eq!(reply, RequestNameReply::PrimaryOwner);
    let other_name = other.unique_name().unwrap().to_string();

    let mut snake = bus.snake();
    let status = snake
        .wait_exit(Duration::from_secs(10))
        .expect("snake must exit");
    let err = snake.stderr();
    assert_eq!(status.code(), Some(EXIT_NAME_TAKEN), "{err}");
    assert_eq!(bus.owner(REGISTRAR), Some(other_name));
    assert_eq!(bus.owner(SNAKE), None);
}

#[test]
fn a_replacing_client_cannot_take_snakes_names() {
    let bus = Bus::new("steal");
    let _snake = bus.snake();
    let owner = bus.wait_owned(SNAKE);

    let thief = bus.connect();
    for name in [REGISTRAR, SNAKE] {
        let reply = thief
            .request_name_with_flags(
                name,
                RequestNameFlags::ReplaceExisting | RequestNameFlags::DoNotQueue,
            )
            .map_err(|e| e.to_string());
        assert!(
            matches!(reply, Ok(RequestNameReply::Exists) | Err(_)),
            "{name}: {reply:?}"
        );
        assert_eq!(bus.owner(name), Some(owner.clone()), "{name}");
    }
}

#[test]
fn snake_exits_promptly_on_sigterm_and_releases_its_names() {
    let bus = Bus::new("term");
    let mut snake = bus.snake();
    bus.wait_owned(SNAKE);
    snake.signal("TERM");
    // The unit's TimeoutStopSec is 5; snake must be well inside it.
    assert!(
        snake.wait_exit(Duration::from_secs(2)).is_some(),
        "snake did not exit within 2 s of SIGTERM"
    );
    for _ in 0..100 {
        if bus.owner(SNAKE).is_none() && bus.owner(REGISTRAR).is_none() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("snake's names outlived it");
}
