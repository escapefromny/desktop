"""Widgets of fixture_gtk3_menu.py about where a menu button sits (G1-11).

Menu buttons outside the header bar, title bar and toolbars act on the
content they sit in, so snake never lists, enters or clicks their menus:
- a GtkListBox "Accounts" (the review's probe): two rows with an icon-only
  menu button (tooltip "Row Options", a popover from a model) holding
  "Remove Account n", and one row with a `use_popover=False` menu button
  (tooltip "Row Menu", a GtkMenu) holding "Forget Account 3";
- a menu button in a plain GtkBox of the content (tooltip "Box Options":
  "Box Action");
- a sidebar: a GtkPaned whose left pane holds a menu button (tooltip "Side
  Options": "Side Action") and whose right pane is a GtkStack page with a
  `use_popover=False` menu button (tooltip "Page Menu": "Page Action").

Every action only appends its name through `log`; showing any of these
menus appends "shown <name>" through `watch`.
"""
from gi.repository import Gtk


def menu_button(add, section, log, watch, tip, label, action, popover=True):
    """An icon-only GtkMenuButton (tooltip `tip`) whose model holds `label`
    running fx.`action`, which logs `action`."""
    add(action)
    button = Gtk.MenuButton(use_popover=popover)
    button.set_menu_model(section((label, f"fx.{action}")))
    button.add(Gtk.Image.new_from_icon_name("view-more-symbolic", Gtk.IconSize.BUTTON))
    button.set_tooltip_text(tip)
    watch(button.get_popover() if popover else button.get_popup(), action)
    return button


def add_widgets(box, add, section, log, watch):
    def mb(*args, **kw):
        return menu_button(add, section, log, watch, *args, **kw)

    accounts = Gtk.ListBox()
    accounts.get_accessible().set_name("Accounts")
    for n, (tip, label, action, popover) in enumerate(
        [
            ("Row Options", "Remove Account 1", "row-remove-1", True),
            ("Row Options", "Remove Account 2", "row-remove-2", True),
            ("Row Menu", "Forget Account 3", "row-forget", False),
        ],
        start=1,
    ):
        row = Gtk.Box()
        row.add(Gtk.Label(label=f"account{n}@example.org"))
        row.add(mb(tip, label, action, popover=popover))
        accounts.add(row)
    box.add(accounts)

    plain = Gtk.Box()
    plain.add(mb("Box Options", "Box Action", "box-action"))
    box.add(plain)

    paned = Gtk.Paned()
    sidebar = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    sidebar.add(mb("Side Options", "Side Action", "side-action"))
    paned.pack1(sidebar)
    stack = Gtk.Stack()
    page = Gtk.Box()
    page.add(mb("Page Menu", "Page Action", "page-action", popover=False))
    stack.add_titled(page, "page", "Page")
    paned.pack2(stack)
    box.add(paned)
