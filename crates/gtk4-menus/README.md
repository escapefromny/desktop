# gtk4-menus

A GIO module (`libefnygtk4menus.so`) that gives unmodified GTK 4 apps an
exported GtkApplication menubar made of their own menus, so that Mutter
announces it (`gtk_menubar_object_path`) and snake reads it as an exported
GMenuModel. Opt-in; installed by `install/` (`--with-gtk4-menus`).

    cargo build --release -p gtk4-menus    # target/release/libefnygtk4menus.so

## How it works

GIO loads every module in `GIO_EXTRA_MODULES` at its first extension-point
lookup, which every GTK 4 app makes before its first window. Then:

1. **Gate, first of all** (`src/gate.rs`). Kill switch: `EFNY_GTK4_MENUS=0`
   in the environment, or the file
   `$XDG_CONFIG_HOME/escapefromny/gtk4-menus.disabled` (default
   `~/.config/escapefromny/gtk4-menus.disabled`). Denylist, by the basename
   of `/proc/self/exe` or of argv[0]: `gnome-shell*`, `mutter*`, `gsd-*`,
   `xdg-desktop-portal*`, `xdg-document-portal`, `xdg-permission-store`,
   `goa-*`, `ibus*`, `gnome-session*`, `gdm*`, `at-spi*`, `evolution-*`,
   `gvfs*`, `dconf-service`, `gnome-keyring*`, `gcr-prompter*`,
   `gcr-ssh-*`, `gcr4-ssh-*`, `tracker*`, `localsearch*`, and GJS running
   one of gnome-shell's own services or an extension helper: a script
   `share/gnome-shell/org.gnome.Shell.*`, `share/gnome-shell/org.gnome.ScreenSaver`
   or under `share/gnome-shell/extensions/`. The Extensions app
   (`gnome-extensions-app`, `gjs -m /usr/share/gnome-shell/org.gnome.Extensions`)
   and `gcr-viewer-gtk4` are apps and run. An unreadable
   `/proc/self` counts as denied. A process that does not pass gets nothing
   else: no dlsym, no hook, no resident pin, and GIO unloads the module.
2. The module pins itself resident (RTLD_NODELETE) and resolves GTK 4 by
   dlsym; it never links GTK. Without GTK 4 at load it looks once more at
   the first GApplication `startup` (GJS and PyGObject load GTK late).
3. At the first `window-added` of a GtkApplicationWindow, before the window
   realizes, it sets an empty GMenu as the app's menubar (show-menubar
   FALSE on the app's windows). A menubar set after realize never reaches
   Mutter, so a window that realized before the module loaded is left
   alone. An app with a menubar of its own is left alone; if the app sets
   one later, the module stands down and gives the windows back their
   show-menubar. While the module is active it watches show-menubar: a
   TRUE the app sets is hidden again and is what the window gets back on
   stand-down.
4. After the window maps, the menubar is filled from the window's own
   menus, chosen by one rule (`src/select.rs`, F1). A menu button's model
   is its `menu-model`, else, when its popover is a GtkPopoverMenu, that
   popover's `menu-model` (G1: Help, Yelp 49, sets only `popover` on its
   primary button); a popover of any other type (Help's Bookmarks: a list
   and buttons) gives none, and no label comes from a popover. A source is
   a GtkMenuButton with a model that is either
   - the primary (hamburger) menu: `primary` set, anywhere but inside a
     popover or dialog, or in search UI below the nearest bar; or
   - a menu button directly in one of the window's bars. Bars are
     GtkHeaderBar, AdwHeaderBar, GtkActionBar (and subclasses, by GType
     name) and the top and bottom bars of an AdwToolbarView (the children
     of an AdwToolbarView with the `top-bar` or `bottom-bar` style class).
     *Directly* means: going up from the button through its parents to the
     window, the first ancestor that is a bar, a popup or search UI is a
     bar, and no popup or search UI lies above that bar either. A popup is
     a GtkPopover (GtkPopoverMenu included: so another menu button's
     popover too) or an AdwDialog; search UI is a GtkSearchBar, a
     GtkSearchEntry or a type whose name ends in `SearchBar` (Text
     Editor's EditorSearchBar), or a subclass of one (a container that
     merely has `Search` in its type name, `FooSearchWindow`, is not).

   A menu button of the second kind with the `open-menu-symbolic` icon is
   the main menu of an app that does not set `primary` (Text Editor 50),
   unless a `primary` one is exported; a non-primary one in the content is
   not exported at all.

   Never a source: a GtkPopoverMenu that is not a menu button's (context
   menus, ones a gesture or the app's code opens, Files' path bar menu), a
   menu button in a popover (Files' search popover), in search UI (Text
   Editor's search options), in the content outside any bar, or in a
   page of a GtkStack or AdwViewStack other than the one it shows (not
   looked at: no log line). Every other menu button left out is logged (`not exported: menu button ... (in a
   popover or dialog | in search UI | not in a header bar or toolbar)`).
   One top-level item per distinct model (same object or same structure),
   the main menu first, then widget order. It is refilled
   (`src/triggers.rs`) when a source model (at any depth) changes, a
   source's popover maps, a menu button the rule takes gets a model or a
   popover, or its GtkPopoverMenu popover gets a model, a
   stack of the window (outside any popup) shows another page, or another
   window becomes active; only those are watched, so nothing a left-out
   popover or button does triggers a refill (a GtkPopoverMenu the app
   replaced on such a button stays watched while it lives: a refill it
   triggers changes nothing), and a refill re-applies the rule. Only the app's
   active window fills it: a change in a background window marks that
   window, and it is refilled when it becomes active.
5. Actions D-Bus cannot reach (widget-class actions, groups inserted on
   widgets) get `win.efny.<action>` proxies that activate the original from
   the widget that owns the menu. Proxies are made only while copying a
   source, so a menu that was never a source never gets one (one that
   stops being a source keeps its proxies: see Limitations). Every refill
   re-targets each proxy in place to the source that shows its action
   now (the first in scan order when several do), and each source
   mirrors its own menu items.

### Markers (P2-2, P2-3, F1)

Every top-level item is a submenu item carrying `x-efny-source` =
`gtk4-menus <version>`, and at most one `x-efny-role`:

| `x-efny-role` | Item | `label` |
|---|---|---|
| `app` | the main menu: the first `primary` source, else the first with the `open-menu-symbolic` icon | the app's name |
| `untitled` | a source with no real label | none: the attribute is absent |
| (absent) | any other source | its real label |

`app` says only "this is the app's primary menu", the way the harvest's
`primary` does: snake places its app-level items (About, Preferences and
Quit in AppName; Keyboard Shortcuts and Help in Help), splits the rest
item by item by action role, and places each section of what has no
role by vote, as it places the harvested primary menu, so the menu
lands the same with or without the module. It does not merge the menu
into AppName (gtk4-inject-r4 H; `docs/plans/menu-sources.md`).

The app's name: the `.desktop` Name of its application id, else the name
the app set with `g_set_application_name`, else one derived from the
application id (`org.gnome.TextEditor` → "Text Editor"), the prgname only
when nothing better exists. A real label is the button's label, else its
tooltip (F1); for the dropdown of an AdwSplitButton, the split button's
label, else its tooltip (never the dropdown's default "More Options").
An icon never gives one: a menu button with neither is untitled. The
module never invents a label (no "Menu N", no "Context Menu", no words
from an icon name); snake places untitled menus itself.
Real labels that collide are made unique ("Options", "Options 2").

### Loading mode

Eager loading (no `giomodule.cache` in the module's directory) is the
supported mode. The module exports no `g_io_module_query`, so
`gio-querymodules` never puts it in a cache: it cannot be made lazy, and a
stale cache cannot delay it.

### Knobs

| Variable | Effect |
|---|---|
| `EFNY_GTK4_MENUS=0` | kill switch (also the file above) |
| `EFNY_GTK4_MENUS_LOG=stderr` or `=<file>` | log what the module does; silent otherwise |
| `EFNY_GTK4_MENUS_PANIC=<guard>` | test-only: that guard panics (the catch is the proof); off unless set |

Every extern "C" entry and GLib callback runs inside `catch_unwind`
(`src/guard.rs`); guard names are kebab-case (`g-io-module-load`,
`late-startup`, `window-added`, `map`, `idle-refresh`, `items-changed`,
`popover-map`, `menu-model-notify` (also `notify::popover`),
`visible-child-notify`,
`active-window`, `menubar-notify`, `show-menubar-notify`,
`existing-windows`, `proxy-activate`, `proxy-change-state`,
`mirror-notify`, `property-notify`, `free-target`, `g-io-module-unload`;
the list is `GUARDS` in `src/guard.rs`).

## Limitations

- **Proxy state (P2-4, decided).** The module never builds a popover. A
  proxy mirrors the enabled and check state of the menu item GTK built for
  it (GtkModelButton, matched by its text to the item's label, mnemonics
  dropped). Until such an item exists, or when two different actions share
  a label in one model, the proxy is enabled and stateless; it becomes
  stateful as soon as the item can be matched (on the next refill). With
  GTK 4.22 the items of a GtkMenuButton's or GtkPopoverMenu's model exist
  from the moment the model is set (the fixture's View Options, a
  stateful search-options group, is stateful at once). Proxies of GTK property actions are stateful from the
  start. Proxied radio items (with a target) stay stateless.
- **Late stand-down.** GTK 4.22 keeps the menubar a window realized with
  as that window's in-window model and ignores a menubar the app sets
  later. When the module stands down after exporting, it empties its own
  menubar and gives back show-menubar; a window given back TRUE then has
  an empty, zero-height GtkPopoverMenuBar (without the module it would
  have none, and the app's later menubar is not drawn in either case).
- Startup export only: a window that realized before the module loaded
  gets nothing (none seen in the tested apps).
- A GJS/PyGObject app that loads GTK 4 only inside its own `startup`
  emission is missed (it stays inert).
- One menubar per app: it shows the active window's menus. While a
  window that is not a GtkApplicationWindow (a dialog) is active, the
  menubar keeps what it showed last.
- **Replaced widgets.** A proxy follows its menu to the widget that owns
  it at the latest refill. Between the app replacing that widget and the
  next refill (any refill trigger of step 4: a source model change, a
  source's popover map, a menu button getting a model or popover, its
  GtkPopoverMenu getting a model, a stack showing another page, an
  active-window change, the window mapping again) the proxy still
  activates the old widget: if it is still alive (detached) it acts on
  that one, if it is gone nothing happens (logged `owner widget gone`).
  When several live menu buttons show the same menu (e.g. in two header
  bars of a split view), the exported copy is the first one's in widget
  order, and its proxies act on that widget, which may not be the
  focused one.
- **Only the main menu and the bars' menus (F1).** Context menus, a
  sidebar's or the content's menu buttons outside any bar, and every menu
  in a popover or search UI stay in the window. Text Editor exports its
  main menu alone: its search options sit in its search bar.
- **Proxies outlive their source.** Proxies are never removed: a proxy
  made while a menu was a source stays (and still activates its action)
  after that menu stops being one, e.g. its button leaves the bars or its
  stack page is hidden. Nothing in the menubar names it any more.
- A menu button that moves into a bar, or out of one, without any change
  a refill watches waits for the next refill.
- An in-window GtkPopoverMenuBar is not exported.
- When GIO loads the module from a worker thread, the windows that exist
  at that moment are looked at from the main loop; one that realized by
  then is left alone.
- Flatpak and snap apps are out of reach (their sandbox has neither the
  environment nor the module).
- **AppArmor-confined apps cannot load the module.** An app with an
  enforcing AppArmor profile that does not allow mapping the module's file
  never gets it. Example: Papers (Document Viewer) on Ubuntu, profile
  `/etc/apparmor.d/usr.bin.papers` (enforcing; it allows reading
  `/usr/local/share/**`, but no rule of it or its abstractions covers
  `/usr/local/lib/escapefromny/`). Opening
  `/usr/local/lib/escapefromny/gio-modules/libefnygtk4menus.so` is denied:
  the kernel logs `apparmor="DENIED" operation="open"` with that path, and
  GIO prints `Failed to load module` for it. The app runs normally without its menubar export, and snake
  falls back to its other sources (the harvest). To check a running app:
  `grep -c efnygtk4menus /proc/<pid>/maps` (0: not loaded), and the
  kernel log, `journalctl -k | grep 'apparmor="DENIED"' | grep
  libefnygtk4menus`. Whether to ship an opt-in local AppArmor rule for
  such apps is an open decision (todo.md); the module and the installer
  change no AppArmor policy.

## Tests

    cargo test -p gtk4-menus                     # unit tests (GIO only)

The integration tests need a display, so they are `#[ignore]`d. They start
a nested headless gnome-shell with private buses (`tests/support/nested.sh`)
and nothing of the running session, with a test-only probe extension
(`tests/support/probe@gtk4-menus.escapefromny`) that reports what Mutter
knows about each window:

    cargo build -p gtk4-menus
    cargo test -p gtk4-menus -- --ignored --test-threads=1

They load the `.so` of the test binary's profile (`target/debug/` for
`cargo test`, `target/release/` for `cargo test --release`), or
`EFNY_GTK4_MENUS_SO=<absolute path>`. The installer ships the release
build, so run them against it too (from the workspace root, default target
dir):

    cargo build --release -p gtk4-menus
    EFNY_GTK4_MENUS_SO=$PWD/target/release/libefnygtk4menus.so \
      cargo test -p gtk4-menus -- --ignored --test-threads=1

`EFNY_GTK4_MENUS_SCRATCH=<dir>` puts the sessions there (default: Cargo's
target tmp dir); `EFNY_GTK4_MENUS_KEEP=1` keeps them. They need
`gnome-shell`, `dbus-daemon`, `gdbus`, `gjs` with libadwaita 1's
typelib (`gir1.2-adw-1`, for the Files- and Help-shaped fixtures
`tests/support/files_fixture.js` and `tests/support/yelp_fixture.js`), `python3-gi`, `gnome-text-editor` and
`gio`.
