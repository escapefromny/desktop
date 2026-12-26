"""Widgets of fixture_gtk3_menu.py about who owns a menu (loaded by path).

- G1-8: popovers that pop up for something other than a menu button are
  that widget's, not menus: a confirmation popover ("Really delete?", a
  "Delete" button) on a plain "Delete..." button, and a context popover
  from a model (Rename Row / Delete Row) on a list box named "Rows". Never
  listed, entered or clicked.
- G1-9: menu buttons whose menu is a GtkMenu, not a popover; GTK 3.24
  lists the GtkMenu's items directly under the button (TOGGLE_BUTTON):
  "Classic" (a model with Run Classic and a More Classic > Deep Classic
  submenu, use_popover off), "HandPopup" (popup = a hand-made GtkMenu with
  Hand Item), and a GtkMenuToolButton "ToolBtn" whose arrow menu holds
  Tool Item.

Every action only appends a line through `log`; showing any of these
popovers or GtkMenus appends "shown <name>" through `watch`.
"""
from gi.repository import Gtk


def add_widgets(header, box, add, section, log, watch):
    delete_button = Gtk.Button(label="Delete...")
    confirm = Gtk.Popover(relative_to=delete_button)
    confirm_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    confirm_box.add(Gtk.Label(label="Really delete?"))
    really = Gtk.Button(label="Delete")
    really.connect("clicked", lambda *_: log("confirm delete"))
    confirm_box.add(really)
    confirm_box.show_all()
    confirm.add(confirm_box)
    watch(confirm, "confirm")
    box.add(delete_button)
    rows = Gtk.ListBox()
    rows.get_accessible().set_name("Rows")
    for text in ("Row One", "Row Two"):
        rows.add(Gtk.Label(label=text))
    add("rename-row")
    add("delete-row")
    context = Gtk.Popover.new_from_model(
        rows, section(("Rename Row", "fx.rename-row"), ("Delete Row", "fx.delete-row"))
    )
    watch(context, "context")
    box.add(rows)

    add("classic-run")
    add("classic-deep")
    classic_model = section(("Run _Classic", "fx.classic-run"))
    classic_model.append_submenu("_More Classic", section(("_Deep Classic", "fx.classic-deep")))
    classic = Gtk.MenuButton(use_popover=False, label="Classic")
    classic.set_menu_model(classic_model)
    watch(classic.get_popup(), "classic")
    for item in classic.get_popup().get_children():
        if item.get_submenu() is not None:
            watch(item.get_submenu(), "classic more")
    header.pack_start(classic)
    header.pack_start(
        Gtk.MenuButton(popup=gtk_menu(log, watch, "hand", "_Hand Item"), label="HandPopup")
    )
    tool_bar = Gtk.Toolbar()
    tool_button = Gtk.MenuToolButton(label="ToolBtn")
    tool_button.set_menu(gtk_menu(log, watch, "tool", "Tool _Item"))
    tool_button.connect("clicked", lambda *_: log("tool button"))
    tool_bar.insert(tool_button, -1)
    box.add(tool_bar)


def gtk_menu(log, watch, name, label):
    """A hand-made GtkMenu with one item that logs "<name>-item"."""
    menu = Gtk.Menu()
    item = Gtk.MenuItem.new_with_mnemonic(label)
    item.connect("activate", lambda *_: log(f"{name}-item"))
    menu.append(item)
    menu.show_all()
    watch(menu, name)
    return menu
