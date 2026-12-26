"""A tray icon by the library most Linux apps use, for the nested shell."""
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("AyatanaAppIndicator3", "0.1")
from gi.repository import AyatanaAppIndicator3 as Indicator  # noqa: E402
from gi.repository import Gtk  # noqa: E402


def say(what):
    print(what, file=sys.stderr, flush=True)


icon = Indicator.Indicator.new("probe", "input-keyboard-symbolic", Indicator.IndicatorCategory.APPLICATION_STATUS)
icon.set_status(Indicator.IndicatorStatus.ACTIVE)
icon.set_label("Media", "Media")
menu = Gtk.Menu()
for label in ("_First", "Second"):
    item = Gtk.MenuItem.new_with_mnemonic(label)
    item.connect("activate", lambda _, label=label: say(f"chose {label}"))
    menu.append(item)
check = Gtk.CheckMenuItem(label="Checked", active=True)
menu.append(check)
menu.show_all()
icon.set_menu(menu)
say("ready")
Gtk.main()
