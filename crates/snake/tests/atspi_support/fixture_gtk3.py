"""GTK3 fixture for harness self-tests on broadwayd (run only inside the
harness): one window titled "Snake Fixture" with a button whose click
appends "clicked" to $FIXTURE_OUT."""
import os
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402

OUT = os.environ["FIXTURE_OUT"]


def log(line):
    with open(OUT, "a") as f:
        f.write(line + "\n")


win = Gtk.Window(title="Snake Fixture")
button = Gtk.Button(label="Poke")
button.connect("clicked", lambda b: log("clicked"))
win.add(button)
win.connect("destroy", Gtk.main_quit)
win.show_all()
log("ready")
sys.exit(Gtk.main())
