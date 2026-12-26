use super::*;

#[test]
fn a_hangup_is_an_unplug() {
    // What a grabbed fd polls once its uinput device is destroyed, as
    // measured on buildserver; a USB disconnect goes the same way.
    let gone = PollFlags::POLLIN | PollFlags::POLLERR | PollFlags::POLLHUP;
    assert_eq!(hangup(gone), Some(End::Unplugged));
    assert_eq!(hangup(PollFlags::POLLHUP), Some(End::Unplugged));
    assert_eq!(hangup(PollFlags::POLLERR), Some(End::Unplugged));
    assert_eq!(
        hangup(PollFlags::POLLERR | PollFlags::POLLHUP),
        Some(End::Unplugged)
    );
}

#[test]
fn an_fd_that_is_not_open_fails() {
    for revents in [
        PollFlags::POLLNVAL,
        PollFlags::POLLNVAL | PollFlags::POLLHUP,
    ] {
        assert!(
            matches!(hangup(revents), Some(End::Failed(e)) if e.contains("POLLNVAL")),
            "{revents:?}"
        );
    }
}

#[test]
fn readable_or_quiet_is_no_end() {
    assert_eq!(hangup(PollFlags::empty()), None);
    assert_eq!(hangup(PollFlags::POLLIN), None);
    assert_eq!(hangup(PollFlags::POLLIN | PollFlags::POLLPRI), None);
}

/// What the wake pipe polls once its Reader is dropped: EOF, readable.
const DROPPED: PollFlags = PollFlags::POLLIN.union(PollFlags::POLLHUP);

#[test]
fn a_hangup_is_reported_even_when_the_reader_was_dropped_too() {
    // The daemon handled the hotplug removal first and dropped the
    // Reader, so both fds are ready in the same poll.
    let gone = PollFlags::POLLIN | PollFlags::POLLERR | PollFlags::POLLHUP;
    for wake in [DROPPED, PollFlags::POLLIN, PollFlags::POLLHUP] {
        assert_eq!(woken(gone, wake), Woken::Ended(End::Unplugged), "{wake:?}");
    }
    assert_eq!(
        woken(PollFlags::POLLERR | PollFlags::POLLHUP, DROPPED),
        Woken::Ended(End::Unplugged)
    );
    assert!(matches!(
        woken(PollFlags::POLLNVAL, DROPPED),
        Woken::Ended(End::Failed(e)) if e.contains("POLLNVAL")
    ));
}

#[test]
fn a_hangup_ends_the_thread_with_the_wake_pipe_quiet() {
    let gone = PollFlags::POLLIN | PollFlags::POLLERR | PollFlags::POLLHUP;
    assert_eq!(
        woken(gone, PollFlags::empty()),
        Woken::Ended(End::Unplugged)
    );
}

#[test]
fn a_dropped_reader_on_a_live_device_is_a_wake_not_an_end() {
    // Disable, reapply, shutdown: the thread reads the EOF and ends
    // without a report, whether or not events are waiting.
    assert_eq!(
        woken(PollFlags::empty(), DROPPED),
        Woken::Ready {
            wake: true,
            device: false
        }
    );
    assert_eq!(
        woken(PollFlags::POLLIN, DROPPED),
        Woken::Ready {
            wake: true,
            device: true
        }
    );
}

#[test]
fn without_a_hangup_each_fd_is_read_when_ready() {
    let cases = [
        (PollFlags::empty(), PollFlags::empty(), false, false),
        (PollFlags::POLLIN, PollFlags::empty(), false, true),
        (PollFlags::empty(), PollFlags::POLLIN, true, false),
        (PollFlags::POLLIN, PollFlags::POLLIN, true, true),
        (
            PollFlags::POLLIN | PollFlags::POLLPRI,
            PollFlags::POLLIN,
            true,
            true,
        ),
    ];
    for (device, wake, want_wake, want_device) in cases {
        assert_eq!(
            woken(device, wake),
            Woken::Ready {
                wake: want_wake,
                device: want_device
            },
            "{device:?} {wake:?}"
        );
    }
}

#[test]
fn enodev_is_an_unplug_and_other_errors_fail() {
    let enodev = io::Error::from_raw_os_error(Errno::ENODEV as i32);
    assert_eq!(ended_by(&enodev), End::Unplugged);
    for errno in [Errno::EIO, Errno::EBADF, Errno::EINVAL, Errno::ENOENT] {
        let e = io::Error::from_raw_os_error(errno as i32);
        assert_eq!(ended_by(&e), End::Failed(e.to_string()), "{errno}");
    }
    let other = io::Error::other("boom");
    assert_eq!(ended_by(&other), End::Failed("boom".into()));
}

#[test]
fn each_end_has_its_message() {
    let dev = DeviceId(7);
    assert_eq!(End::Unplugged.report(dev), DeviceMsg::Unplugged { dev });
    assert_eq!(
        End::Failed("EIO".into()).report(dev),
        DeviceMsg::Gone {
            dev,
            error: "EIO".into()
        }
    );
}
