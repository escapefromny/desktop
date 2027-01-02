#!/usr/bin/env python3
"""A desktop portal that only says how the desktop looks: light, dark or kde."""
import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

KDE = "org.kde.kdeglobals.Colors:"


def look(scheme, accent):
    parts = tuple(int(accent[i : i + 2], 16) / 255 for i in (0, 2, 4))
    return {
        "org.freedesktop.appearance": {
            "color-scheme": GLib.Variant("u", scheme),
            "accent-color": GLib.Variant("(ddd)", parts),
            "contrast": GLib.Variant("u", 0),
        }
    }


LOOKS = {
    "light": look(0, "9141ac"),
    "dark": look(1, "ed5b00"),
    # Solarized Light, which is neither GNOME's look nor Breeze.
    "kde": look(2, "2aa198")
    | {
        KDE + "Window": {
            "BackgroundNormal": GLib.Variant("s", "238,232,213"),
            "ForegroundNormal": GLib.Variant("s", "88,110,117"),
            "ForegroundInactive": GLib.Variant("s", "131,148,150"),
            "ForegroundLink": GLib.Variant("s", "38,139,210"),
        },
        KDE + "View": {"BackgroundNormal": GLib.Variant("s", "253,246,227")},
        KDE + "Selection": {
            "BackgroundNormal": GLib.Variant("s", "42,161,152"),
            "ForegroundNormal": GLib.Variant("s", "253,246,227"),
        },
    },
}
SETTINGS = LOOKS[sys.argv[1]]
NODE = Gio.DBusNodeInfo.new_for_xml(
    """<node><interface name="org.freedesktop.portal.Settings">
<method name="ReadAll"><arg type="as" direction="in"/><arg type="a{sa{sv}}" direction="out"/></method>
<method name="ReadOne"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
<method name="Read"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
<signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal>
</interface></node>"""
)


def call(_bus, _sender, _path, _interface, method, args, invocation):
    if method == "ReadAll":
        (wanted,) = args.unpack()
        found = {name: s for name, s in SETTINGS.items() if name in wanted}
        invocation.return_value(GLib.Variant("(a{sa{sv}})", (found,)))
        return
    value = SETTINGS.get(args.unpack()[0], {}).get(args.unpack()[1])
    if value is None:
        invocation.return_dbus_error("org.freedesktop.portal.Error.NotFound", "no such setting")
    else:
        # The old one, which libadwaita calls, has a variant in a variant.
        value = GLib.Variant("v", value) if method == "Read" else value
        invocation.return_value(GLib.Variant("(v)", (value,)))


def serve(bus, _name):
    bus.register_object("/org/freedesktop/portal/desktop", NODE.interfaces[0], call, None, None)


Gio.bus_own_name(Gio.BusType.SESSION, "org.freedesktop.portal.Desktop", Gio.BusNameOwnerFlags.NONE, serve, None, None)
GLib.MainLoop().run()
