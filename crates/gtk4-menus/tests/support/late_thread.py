#!/usr/bin/python3 -I
"""A PyGObject GTK 4 app for gtk4-menus' nested tests (fixture_export.rs):
GIO loads the module from a worker thread (LATE_LOAD=<module dir>) after the
window joined the app. The module must not touch GTK on that thread; it
looks at the existing windows from the main loop instead. Prints READY on
stderr once the window mapped."""

import os
import sys
import threading

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gio, Gtk  # noqa: E402


def activate(app):
    win = Gtk.ApplicationWindow(application=app, title="Late Thread")
    m = Gio.Menu()
    m.append("About", "app.about")
    win.set_child(Gtk.MenuButton(menu_model=m, primary=True))
    worker = threading.Thread(target=Gio.io_modules_scan_all_in_directory, args=(os.environ["LATE_LOAD"],))
    worker.start()
    worker.join()
    print("LATE-LOADED-ON-WORKER", file=sys.stderr, flush=True)
    win.connect("map", lambda _w: GLib.timeout_add(600, lambda: print("READY", file=sys.stderr, flush=True) or False))
    win.present()


app = Gtk.Application(application_id="com.escapefromny.Gtk4MenusLateThread")
app.connect("activate", activate)
app.run([])
