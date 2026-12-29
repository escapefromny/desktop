"""An app that says where its windows' menus are by the protocol itself: a
command a line on stdin, "ok" (or what went wrong) on stdout."""
import ctypes
import os
import sys

import gi

gi.require_version('Gtk', '4.0')
gi.require_version('GdkWayland', '4.0')
from gi.repository import GdkWayland, GLib, Gtk  # noqa: E402,F401

P, U, I, S = ctypes.c_void_p, ctypes.c_uint32, ctypes.c_int, ctypes.c_char_p
wl = ctypes.CDLL('libwayland-client.so.0')
gtk = ctypes.CDLL('libgtk-4.so.1')


class Message(ctypes.Structure):
    _fields_ = [('name', S), ('signature', S), ('types', P)]


class Interface(ctypes.Structure):
    _fields_ = [('name', S), ('version', I), ('n', I), ('methods', P), ('m', I), ('events', P)]


for f in ('wl_proxy_marshal_flags', 'wl_proxy_create_wrapper'):
    getattr(wl, f).restype = P
for f in ('gdk_wayland_display_get_wl_display', 'gdk_wayland_surface_get_wl_surface', 'gdk_display_get_default'):
    getattr(gtk, f).restype = P
wl.wl_proxy_get_version.restype = U
wl.wl_proxy_get_version.argtypes = [P]

surface_type = ctypes.addressof(Interface.in_dll(wl, 'wl_surface_interface'))
registry_type = Interface.in_dll(wl, 'wl_registry_interface')
none = (P * 2)(None, None)
NONE = ctypes.addressof(none)
menu_calls = (Message * 2)(Message(b'set_address', b'ss', NONE), Message(b'release', b'', NONE))
menu_type = Interface(b'org_kde_kwin_appmenu', 2, 2, ctypes.addressof(menu_calls), 0, None)
create_types = (P * 2)(ctypes.addressof(menu_type), surface_type)
manager_calls = (Message * 2)(Message(b'create', b'no', ctypes.addressof(create_types)), Message(b'release', b'2', NONE))
manager_type = Interface(b'org_kde_kwin_appmenu_manager', 2, 2, ctypes.addressof(manager_calls), 0, None)

Gtk.init()
display = P(gtk.gdk_wayland_display_get_wl_display(P(gtk.gdk_display_get_default())))
offers = []


@ctypes.CFUNCTYPE(None, P, P, U, S, U)
def offered(_data, _registry, name, interface, version):
    if interface == manager_type.name:
        offers.append((name, version))


@ctypes.CFUNCTYPE(None, P, P, U)
def withdrawn(_data, _registry, _name):
    pass


registry = P(wl.wl_proxy_marshal_flags(display, U(1), ctypes.byref(registry_type), U(1), U(0), None))
listener = (P * 2)(ctypes.cast(offered, P), ctypes.cast(withdrawn, P))
wl.wl_proxy_add_listener(registry, listener, None)
wl.wl_display_roundtrip(display)

windows, menus, manager = {}, {}, None


def bind():
    global manager
    name, version = offers[0]
    manager = P(wl.wl_proxy_marshal_flags(registry, U(0), ctypes.byref(manager_type), U(version), U(0),
                                          U(name), manager_type.name, U(version), None))


def realize(name):
    windows[name] = Gtk.Window(title=name, default_width=200, default_height=100)
    windows[name].realize()


def menu(name, window):
    surface = P(gtk.gdk_wayland_surface_get_wl_surface(P(hash(windows[window].get_surface()))))
    menus[name] = P(wl.wl_proxy_marshal_flags(manager, U(0), ctypes.byref(menu_type), U(2), U(0), None, surface))


def address(name, service, path):
    wl.wl_proxy_marshal_flags(menus[name], U(0), None, U(2), U(0), S(service.encode()), S(path.encode()))


def release(name):
    wl.wl_proxy_marshal_flags(menus.pop(name), U(1), None, U(2), U(1))


commands = {
    'offers': lambda: print(len(offers), *offers[0], flush=True),
    'bind': bind,
    'realize': realize,
    'show': lambda n: windows[n].present(),
    'hide': lambda n: windows[n].set_visible(False),
    'close': lambda n: windows.pop(n).destroy(),
    'menu': menu,
    'address': address,
    'release': release,
    # Ends the connection with an error of the app's.
    'bad': lambda: wl.wl_proxy_marshal_flags(manager, U(0), ctypes.byref(menu_type), U(2), U(0), None, registry),
}


def command(*_):
    line = sys.stdin.readline().split()
    if not line:
        sys.exit(0)
    try:
        commands[line[0]](*line[1:])
    except Exception as e:
        print(repr(e), file=sys.stderr, flush=True)
        os._exit(1)
    if wl.wl_display_roundtrip(display) < 0:
        os._exit(2)
    print('ok', flush=True)
    return True


GLib.io_add_watch(0, GLib.PRIORITY_DEFAULT, GLib.IO_IN | GLib.IO_HUP, command)
print('ok', flush=True)
GLib.MainLoop().run()
