"""GTK3 menu fixture for G1 (run only inside the harness, on broadwayd).

One window titled "Snake Fixture" with:
- a header bar holding a "Main Menu" menu button whose popover menu (from a
  GMenuModel) has three sections: Poke / Gated Thing (disabled until
  Unlock Gated runs) / Unlock Gated; a check item Show Grid and two radio
  items Mode A / Mode B; a Zoom submenu with Zoom In / Zoom Out;
- a "Tools" menu button with a second, one-section popover menu;
- a "Search" menu button whose popover is not a menu (an entry and a
  button): G1 must ignore it;
- a classic menu bar (GtkMenuBar from a model) with a File menu, whose
  New shows the accelerator <Primary>n;
- a combo box (Alpha / Beta): a form value, never a menu (G1-1);
- three GtkPopoverMenus built by hand, as in GTK3's GtkPopoverMenu docs
  (G1-2), on menu buttons "Doc" (Frob, More > Foo / Bar, no back button),
  "Hdr" (a "Things" label, Advanced > Danger Now and a "Back" button,
  Safe) and "Prefs" (Reset, Sort By > Name / Date, whose page starts
  with GTK's usual back button, labelled like its opener);
- the widgets of gtk3_menu_owners.py: popovers that are not a menu
  button's (G1-8), and menu buttons whose menu is a GtkMenu (G1-9);
- the widgets of gtk3_menu_places.py: menu buttons in list rows, content,
  a sidebar and a stack page, which are not the app's menus (G1-11).

Every action only appends a line to $FIXTURE_OUT; nothing here touches
files, power, disks or the network. Showing any popover, any GtkMenu of
the menu bar, or the combo box's list, appends "shown <name>", so tests
can assert that nothing was ever shown; changing the combo box's value
appends "combo <value>", and a hand-built popover switching its page
appends "page <button> <page>".
"""
import importlib.util
import os
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gio, GLib, Gtk  # noqa: E402

OUT = os.environ["FIXTURE_OUT"]


def load(name):
    """A module next to this file (python -I leaves this dir off sys.path)."""
    sys.dont_write_bytecode = True
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), f"{name}.py")
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def log(line):
    with open(OUT, "a") as f:
        f.write(line + "\n")


group = Gio.SimpleActionGroup()


def add(name, callback=None, enabled=True):
    a = Gio.SimpleAction.new(name, None)
    a.set_enabled(enabled)
    a.connect("activate", callback or (lambda *_: log(name)))
    group.add_action(a)
    return a


add("poke")
gated = add("gated", enabled=False)
add("unlock", lambda *_: (gated.set_enabled(True), log("unlock")))
add("zoom-in")
add("zoom-out")
add("tool-one")
add("tool-two")
add("file-new")
add("file-open", enabled=False)
add("recent-one")
for name in ("frob", "foo", "bar", "danger", "safe", "reset", "name", "date"):
    add(name)
toolbar = Gio.SimpleAction.new_stateful("toolbar", None, GLib.Variant.new_boolean(True))
toolbar.connect(
    "activate",
    lambda a, _p: (
        a.set_state(GLib.Variant.new_boolean(not a.get_state().get_boolean())),
        log(f"toolbar {str(a.get_state().get_boolean()).lower()}"),
    ),
)
group.add_action(toolbar)

grid = Gio.SimpleAction.new_stateful("grid", None, GLib.Variant.new_boolean(False))


def toggle_grid(action, _param):
    value = not action.get_state().get_boolean()
    action.set_state(GLib.Variant.new_boolean(value))
    log(f"grid {str(value).lower()}")


grid.connect("activate", toggle_grid)
group.add_action(grid)

mode = Gio.SimpleAction.new_stateful(
    "mode", GLib.VariantType.new("s"), GLib.Variant.new_string("a")
)


def set_mode(action, param):
    action.set_state(param)
    log(f"mode {param.get_string()}")


mode.connect("activate", set_mode)
group.add_action(mode)


def section(*items):
    m = Gio.Menu()
    for label, action in items:
        m.append(label, action)
    return m


main = Gio.Menu()
main.append_section(
    None,
    section(("_Poke", "fx.poke"), ("_Gated Thing", "fx.gated"), ("_Unlock Gated", "fx.unlock")),
)
toggles = Gio.Menu()
toggles.append("Show _Grid", "fx.grid")
toggles.append("Mode _A", "fx.mode::a")
toggles.append("Mode _B", "fx.mode::b")
main.append_section("Display", toggles)
zoom = section(("Zoom _In", "fx.zoom-in"), ("Zoom _Out", "fx.zoom-out"))
more = Gio.Menu()
more.append_submenu("_Zoom", zoom)
main.append_section(None, more)

tools = section(("Tool _One", "fx.tool-one"), ("Tool _Two", "fx.tool-two"))

bar = Gio.Menu()
file_menu = Gio.Menu()
file_new = Gio.MenuItem.new("_New", "fx.file-new")
file_new.set_attribute_value("accel", GLib.Variant.new_string("<Primary>n"))
file_top = Gio.Menu()
file_top.append_item(file_new)
file_top.append("_Open", "fx.file-open")
file_menu.append_section(None, file_top)
file_more = Gio.Menu()
file_more.append("Show _Toolbar", "fx.toolbar")
file_more.append_submenu("_Recent", section(("Recent _One", "fx.recent-one")))
file_menu.append_section(None, file_more)
bar.append_submenu("_File", file_menu)

win = Gtk.Window(title="Snake Fixture")
win.insert_action_group("fx", group)


def watch(popover, name):
    popover.connect("show", lambda *_: log(f"shown {name}"))


header = Gtk.HeaderBar(title="Snake Fixture", show_close_button=False)
main_button = Gtk.MenuButton(menu_model=main)
main_button.add(Gtk.Image.new_from_icon_name("open-menu-symbolic", Gtk.IconSize.BUTTON))
main_button.get_accessible().set_name("Main Menu")
watch(main_button.get_popover(), "main")
header.pack_end(main_button)

tools_button = Gtk.MenuButton(menu_model=tools, label="Tools")
watch(tools_button.get_popover(), "tools")
header.pack_start(tools_button)

search_popover = Gtk.Popover()
search_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
search_box.add(Gtk.Entry(text="find me"))
search_box.add(Gtk.Button(label="Go"))
search_box.show_all()
search_popover.add(search_box)
search_button = Gtk.MenuButton(popover=search_popover, label="Search")
watch(search_popover, "search")
header.pack_start(search_button)
win.set_titlebar(header)

box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
menu_bar = Gtk.MenuBar.new_from_model(bar)
box.add(menu_bar)


def watch_menus(shell, name):
    """Watches every GtkMenu under a menu shell, submenus included."""
    for child in shell.get_children():
        sub = child.get_submenu() if isinstance(child, Gtk.MenuItem) else None
        if sub is not None:
            watch(sub, f"{name} {child.get_label()}")
            watch_menus(sub, name)


watch_menus(menu_bar, "bar")
box.add(Gtk.Label(label="content"))
combo = Gtk.ComboBoxText()
for value in ("Alpha", "Beta"):
    combo.append_text(value)
combo.set_active(0)
combo.connect("changed", lambda c: log(f"combo {c.get_active_text()}"))
combo.connect("notify::popup-shown", lambda c, _p: log("shown combo"))
box.add(combo)


def model_button(text, action=None, menu=None, inverted=False):
    b = Gtk.ModelButton(text=text, inverted=inverted)
    if action:
        b.set_action_name(action)
    if menu:
        b.set_property("menu-name", menu)
    return b


def hand_built(label, pages):
    """A GtkPopoverMenu filled page by page; the first page is "main"."""
    popover = Gtk.PopoverMenu()
    for children, submenu in pages:
        page = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        for c in children:
            page.add(c)
        popover.add(page)
        if submenu:
            popover.child_set_property(page, "submenu", submenu)
    stack = popover.get_child()
    stack.show_all()
    stack.connect(
        "notify::visible-child-name",
        lambda s, _p: log(f"page {label} {s.get_visible_child_name()}"),
    )
    watch(popover, label)
    header.pack_start(Gtk.MenuButton(popover=popover, label=label))


hand_built(
    "Doc",
    [
        ([model_button("Frob", "fx.frob"), model_button("More", menu="more")], None),
        ([model_button("Foo", "fx.foo"), model_button("Bar", "fx.bar")], "more"),
    ],
)
hand_built(
    "Hdr",
    [
        (
            [
                Gtk.Label(label="Things"),
                model_button("Advanced", menu="danger"),
                model_button("Safe", "fx.safe"),
            ],
            None,
        ),
        (
            [
                model_button("Danger Now", "fx.danger"),
                model_button("Back", menu="main", inverted=True),
            ],
            "danger",
        ),
    ],
)
hand_built(
    "Prefs",
    [
        ([model_button("Reset", "fx.reset"), model_button("Sort By", menu="sort")], None),
        (
            [
                model_button("Sort By", menu="main", inverted=True),
                model_button("Name", "fx.name"),
                model_button("Date", "fx.date"),
            ],
            "sort",
        ),
    ],
)

add_widgets = load("gtk3_menu_owners").add_widgets
add_widgets(header, box, add, section, log, watch)
load("gtk3_menu_places").add_widgets(box, add, section, log, watch)

win.add(box)
win.connect("destroy", Gtk.main_quit)
win.show_all()
log("ready")
sys.exit(Gtk.main())
