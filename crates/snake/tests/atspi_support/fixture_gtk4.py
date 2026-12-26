"""GTK4 fixture app for the AT-SPI tests (run only inside the harness).

Window "Snake Fixture" with:
- app.hello          application action
- win.ping           window action
- win.gated          starts DISABLED; win.toggle-gate flips it
- win.toggle-gate    flips win.gated's enabled state
- win.flag           stateful boolean toggle
- win.with-param     takes a string parameter (GTK lists none of these)
- win.focus-entry    moves keyboard focus to the Entry
- win.focus-view     moves keyboard focus to the TextView
- panel.poke         widget-class action installed on FixturePanel, a child
                     widget, so it is not on the frame's own list
- an Entry, a selectable Label and a TextView, each with its own text; the
  TextView has the focus at start. GTK installs clipboard.*, selection.*,
  text.*, misc.*, menu.* on each of them (the widget-scoped groups).

Every activation appends one line to $FIXTURE_OUT, which the test reads.
So do changes that tell where an action ran: "sel:<widget>:<text>" when a
widget's selection becomes non-empty or changes, "clipboard=<text>" when
the clipboard changes, "active=<bool>" when the window's is-active changes,
and "focus=<widget>" when its focus widget changes.
"""
import os
import sys

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gio, GLib, Gtk  # noqa: E402

OUT = os.environ["FIXTURE_OUT"]


def log(line):
    with open(OUT, "a") as f:
        f.write(line + "\n")


class FixturePanel(Gtk.Box):
    __gtype_name__ = "FixturePanel"

    def __init__(self):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.append(Gtk.Label(label="panel"))
        self.append(Gtk.Button(label="A button"))


FixturePanel.install_action("panel.poke", None, lambda w, n, p: log("panel.poke"))


def simple(win, name, fn, param=None):
    a = Gio.SimpleAction.new(name, param)
    a.connect("activate", fn)
    win.add_action(a)
    return a


def bounds(widget):
    """(start, end) of the widget's selection, or None when empty."""
    if isinstance(widget, Gtk.TextView):
        b = widget.get_buffer().get_selection_bounds()
        return (b[0].get_offset(), b[1].get_offset()) if b else None
    r = widget.get_selection_bounds()
    # Label and Editable answer (has_selection, start, end).
    if r and r[0] and r[1] != r[2]:
        return (r[1], r[2])
    return None


def text_of(widget, b):
    if isinstance(widget, Gtk.TextView):
        buf = widget.get_buffer()
        return buf.get_text(buf.get_iter_at_offset(b[0]), buf.get_iter_at_offset(b[1]), False)
    t = widget.get_text() if not isinstance(widget, Gtk.Label) else widget.get_label()
    return t[b[0]:b[1]]


def watch(win, widgets):
    last = {}

    def poll():
        for name, w in widgets.items():
            b = bounds(w)
            if b != last.get(name):
                last[name] = b
                if b:
                    log("sel:%s:%s" % (name, text_of(w, b)))
        return True

    GLib.timeout_add(30, poll)

    names = {id(w): n for n, w in widgets.items()}
    win.connect("notify::is-active", lambda w, p: log("active=%s" % w.is_active()))
    win.connect(
        "notify::focus-widget",
        lambda w, p: log("focus=%s" % names.get(id(w.get_focus()), type(w.get_focus()).__name__)),
    )

    clip = win.get_display().get_clipboard()

    def on_text(c, res):
        try:
            log("clipboard=%s" % c.read_text_finish(res))
        except GLib.Error as e:
            log("clipboard-error=%s" % e.message)

    clip.connect("changed", lambda c: c.read_text_async(None, on_text))


def on_activate(app):
    win = Gtk.ApplicationWindow(application=app, title="Snake Fixture")
    simple(win, "ping", lambda a, p: log("win.ping"))
    gated = simple(win, "gated", lambda a, p: log("win.gated"))
    gated.set_enabled(False)

    def toggle_gate(a, p):
        gated.set_enabled(not gated.get_enabled())
        log("gate %s" % ("on" if gated.get_enabled() else "off"))

    simple(win, "toggle-gate", toggle_gate)

    flag = Gio.SimpleAction.new_stateful("flag", None, GLib.Variant("b", False))

    def on_flag(a, p):
        a.set_state(GLib.Variant("b", not a.get_state().get_boolean()))
        log("flag=%s" % a.get_state().get_boolean())

    flag.connect("activate", on_flag)
    win.add_action(flag)
    simple(win, "with-param", lambda a, p: log("win.with-param"), GLib.VariantType.new("s"))

    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    box.append(FixturePanel())
    entry = Gtk.Entry(text="entry text")
    box.append(entry)
    label = Gtk.Label(label="label text", selectable=True)
    box.append(label)
    view = Gtk.TextView()
    view.get_buffer().set_text("textview text")
    box.append(view)
    win.set_child(box)
    simple(win, "focus-entry", lambda a, p: entry.grab_focus())
    simple(win, "focus-view", lambda a, p: view.grab_focus())

    watch(win, {"Entry": entry, "Label": label, "TextView": view})
    win.present()
    view.grab_focus()
    log("ready")


app = Gtk.Application(application_id="org.example.SnakeFixture",
                      flags=Gio.ApplicationFlags.NON_UNIQUE)
hello = Gio.SimpleAction.new("hello", None)
hello.connect("activate", lambda a, p: log("app.hello"))
app.add_action(hello)
app.connect("activate", on_activate)
sys.exit(app.run([sys.argv[0]]))
