# hauk

A small library that GNOME Shell loads, so that apps on Wayland can say
where their windows' menus are. Hauk tells snake where to go; snake reads
the menus and the menu bar shows them.

    cargo build --release -p hauk    # target/release/libhauk.so

## Why

On X11 an app names a window by its number when it registers a menu. On
Wayland it has no such number, so apps say it through a protocol of KDE's
instead, `org_kde_kwin_appmenu_manager`: "the menu of this surface is at
this D-Bus address". Chrome, Electron and Qt apps offer their menus only
to a desktop that has the protocol. GNOME does not, so without hauk these
apps have the standard menus alone. Nothing is loaded into the apps.

| App | With hauk |
|---|---|
| Chrome, Qt | says each window's address through the protocol |
| Electron | sees that the protocol is there, then registers with snake's `com.canonical.AppMenu.Registrar`; snake knows it by its process |

Only the dbusmenu kind of menu comes this way. GTK apps are snake's and
`crates/gtk4-menus`' business.

## How it works

1. The extension (`extension/src/hauk/`) has GIO load every module in
   `/usr/local/lib/escapefromny/shell`, once, when the menu bar is on. That
   directory holds `libhauk.so` alone.
2. `src/ffi.rs` looks up what it needs of the shell, Mutter and
   libwayland-server. If anything is missing (another version, an X11
   session, a process that is no shell) hauk does nothing.
3. `src/protocol.rs` adds the global to the shell's Wayland display, and
   keeps what apps say in `src/menus.rs`. An address may come before its
   window does, and a window that was hidden is a new one when it is back.
4. `src/lib.rs` tells snake: `SetWindowMenu(window, service, path)` of
   `com.escapefromny.snake.Windows`, with the shell's own window number. It
   does not wait for an answer, and tells a snake that starts later
   everything again.

It stays loaded until the session ends, since apps may be using it.

## Safety

This runs in the compositor: a crash ends the session. So there is little
of it, it reads no menus, and

- every function C calls runs in `guard`, where a panic ends;
- it starts by leaving `~/.cache/escapefromny/hauk.starting`, which it
  removes after 30 seconds or when the session ends in order. If it finds
  the file, the last session crashed just after the start, and it sits this
  one out;
- it can be turned off, from the next login on, with
  `touch ~/.config/escapefromny/hauk.disabled` (or `EFNY_HAUK=0` in the
  shell's environment).

What it says goes to the shell's log: `journalctl --user -b | grep hauk`.

## Tests

    cargo test -p hauk
    cargo build -p hauk -p escapefromny
    cargo test -p hauk --test shell -- --ignored --test-threads 1

The last runs a headless GNOME Shell in a session of its own, with snake and
an app that speaks the protocol (`tests/app.py`): windows that come late,
are hidden, close or lose their app; snake restarting; addresses that are
none; and a panic in each callback, which the shell must outlive.
