# Plan: menu sources beyond exported menus

Status: approved
Owner: Brandon Sneed
Base: daemon `master` @ 565493d (snake install), extension `master` @ 5354a5d
Date: 2026-12-07
Amended: 2026-12-20, the gtk4-menus GIO module (GM1), approved by Brandon,
2026-12-20

## Objective

Give snake real menus for the apps people actually use on GNOME Wayland,
where almost no app exports a menu. Labels, structure, shortcuts and
enabled state should come from the app itself wherever possible, and items
should run the app's own actions instead of synthesized keystrokes.
Curated configs remain the fallback, not the main source.

## Why

- Dogfooding (2026-11-29): almost every app falls back to the accel
  configs. No app's menus have come through `org.gtk.Menus` or dbusmenu.
- The GTK module plumbing in `todo.md` (appmenu-gtk-module, `GTK_MODULES`,
  `UBUNTU_MENUPROXY`, `Gtk/ShellShowsMenubar`) is dropped (decision,
  2026-12-07). GTK4 has no loadable modules, appmenu-gtk-module is unreliable
  on Wayland, and it only ever helped old-style GTK2/3 menubars.
  Decision (Brandon, 2026-12-20), **approved by Brandon, 2026-12-20**: the
  drop stands for appmenu-gtk-module, `GTK_MODULES` and
  `UBUNTU_MENUPROXY`, but one exception is approved: an opt-in GIO module
  for GTK 4, gtk4-menus (GM1). GTK 4 has no GTK modules, yet GIO still
  loads every module named by `GIO_EXTRA_MODULES` at the first
  extension-point lookup, which every GTK 4 app makes before its first
  window. That is a real loading vector: the spike showed the module
  giving unmodified GTK 4 apps (Text Editor, Files, Calculator,
  Characters) an exported menubar that Mutter announces and snake reads,
  with real activation, no visible UI change and no measurable startup
  cost.
  It is off by default, and only for GTK 4 GtkApplications.
  One piece of the old appmenu-gtk-module path stays in snake's GMenu
  reader, since the module is still installed on devpc and can be active
  in X11 sessions (gtk4-inject-r2 RB2-4): a `unity.*` item, which only
  that module's exported menubar has, is activated on the menubar path,
  where the module serves its org.gtk.Actions. An untargeted item is
  `Activate(name, [], {})`; a targeted one passes the item's own target
  as the parameter, in the type the item gave it. Snake never calls
  DescribeAll on a menus path (F3), so `unity.*` states stay unknown
  (shown enabled, no checkmark) and a target is not checked against the
  action's parameter type. The org.gtk.Actions.Changed match rule on the
  menubar path stays for the same reason (RB2-7).

## Findings (spikes on devpc, 2026-12-07)

Tested with Files, Text Editor, Ptyxis, Loupe, Settings, Logs, Disk Usage,
Clocks, Disks, and Passwords and Keys, on GNOME 50 Wayland.

### F1: `org.gtk.Actions.DescribeAll` is thin

- Gives action names, enabled flag, parameter type and current state only:
  no labels, no accelerators, no list of choices for stateful actions.
- Modern GTK4/libadwaita apps export almost nothing: Text Editor, Loupe and
  Settings expose only `app.*` boilerplate and zero `win.*` actions. Their
  real commands are widget-class actions, which GTK does not put on D-Bus.
- Older-style GTK apps export real commands with live enabled state (Disks
  26 `win.*`, Passwords and Keys 11, Disk Usage 16).

### F2: AT-SPI exposes every reachable action on the window

- GTK4 publishes its accessibility tree even with `org.a11y.Status
  IsEnabled=false` and `toolkit-accessibility=false`.
- The window (frame) node's Action interface lists every action reachable
  from it, widget-class actions included: Text Editor 35 (`page.save`,
  `page.save-as`, `page.print`, `settings.*`), Files 40 (`view.*` file
  operations), Ptyxis 23.
- `do_action` on the frame runs the action: Text Editor's
  `settings.show-line-numbers` toggled the real setting.
- **Enabled state is presence in the list, and the list is live.** Disabled
  and parameterized actions are absent. Selecting files in Files added 16
  `view.*` actions (copy, cut, rename, move-to-trash...); deselecting
  restored the original list exactly.
- Whole-tree walks take 0.03 to 0.9 s per app. The frame action list is a
  single call and has not been timed on its own (P0.6).

### F3: GTK4 labels and structure are inside the installed binary

- `gresource list|extract <binary>` reads the app's compiled `.ui` files.
  Text Editor's `editor-window.ui` holds `primary_menu_model` and `tab_menu`
  as label/action pairs (`_Save` → `page.save`). Files carries 63 resources,
  including its view and context menus.
- Shortcuts dialogs list accelerators by title (Text Editor: 51), but the
  new format has no action names, so matching to actions is by title.
- Rust apps (Loupe) have no readable gresource in the binary or under
  `/usr/share` (P0.4).

### F4: GTK3 menus are already built in the tree

- Disks and Passwords and Keys list no frame actions, but their popover
  menu items are prebuilt nodes with labels, mnemonics and enabled state
  (`Format Disk…` is disabled until a drive is selected). No accelerators.
- Clicking an item through AT-SPI works without the menu appearing:
  `About Disks` opened its dialog with the popover never shown.

### F5: Chromium and Electron need accessibility switched on

- With accessibility off they expose almost nothing (Claude Desktop: 3
  nodes).
- Options: per-app `--force-renderer-accessibility[=basic|form-controls|complete]`,
  `ACCESSIBILITY_ENABLED=1` (every Chromium app), or global GNOME
  accessibility (every toolkit). All cost performance. Apps that draw menus
  in HTML (VS Code, Slack, Discord) need the expensive page tree.
- Decision (Brandon, 2026-12-08): Electron and Chromium apps rely on curated
  menus. No accessibility opt-in, per app or global.

## Design

### The menu bar frame

Every app gets the same bar (Brandon, 2026-12-07), in the macOS order:

**AppName · File · Edit · View · [the app's own menus] · Window · Help**

- **AppName** stays first: About, Check for Updates, Preferences (or
  Settings), Quit.
- **File, Edit, View, Window, Help** are always present, each with a
  baseline so none is ever empty: Edit has undo, redo, cut, copy, paste and
  select all (keystrokes work in nearly any app); View has fullscreen;
  Window has the window management that the AppName menu holds today
  (minimize, maximize, fullscreen, move to monitor or workspace), which
  moves there; Help has the app's help, Keyboard Shortcuts and its homepage
  when known. An app's own entries are added to the baseline, never instead
  of it.
- **The app's other top-level menus** go between View and Window, in the
  app's order.
- **Untitled menus are never top-levels** (gtk4-inject-r2 F2). A source
  menu with no title of its own (a harvested menu whose items have no
  role; the gtk4-menus module's top-level submenu with no `label`, marked
  `x-efny-role` = `untitled`; a GTK3 menu with no title, or titled only
  by GTK's own name for a menu button the app did not name, "Menu" or its
  `gtk30` translation in the app's locale (gtk4-inject-r2 RB2-1); a menu
  labelled with just the app's name; an untagged menu whose label only says
  what a menu button is, "Main Menu", "Menu", "Primary Menu" or
  "Application Menu", in English only) is placed item by item, then
  section by section (gtk4-inject-r4 H, Brandon, 2026-12-21):
  - **Rule 1, app-level items.** An item run by an app-level standard
    action goes to the frame's place for that command, at any depth of
    the menu: About, Preferences/Settings and Quit by an `app.` action
    (`app.about`, `app.show-preferences`, `app.settings`; not `win.about`
    or `doc.settings`, RB2-3) to AppName; Keyboard Shortcuts and Help by
    an `app.` or `win.` action (the scopes of the standard names, GTK's
    own `win.show-help-overlay`; not `doc.help`) to Help. When the frame
    already shows that command the item is left out, so each shows once.
    Dedupe has already moved each standard command's winning item from
    the direct children of any menu, titled or not, in any scope and by
    keystroke and label too (`win.about`, Yelp's "About Help"), as it
    always has; rule 1 adds nested items and later copies. No menu goes
    to AppName whole: an app's primary (hamburger) menu is its whole menu
    folded into one button, not a macOS app menu, and a menu holding
    About is not the app's either. A section or submenu rule 1 empties
    goes; a submenu it takes nothing from stays, whatever it holds: a
    lazily served one (a GMenuModel's nested submenu, which the
    gtk4-menus module's menus hold unread on focus; a dbusmenu submenu
    not primed yet) has no children read when the frame is built, and is
    still an entry of the menu (R4-1).
  - **Rules 2 to 5, each section left.** By its items' votes
    (conventional key, action name and verbs, state), the majority per
    section, with ties and no signal going to View, each section its own
    separated run, in the app's order. The verbs (`frame::votes::VERBS`,
    a word of the action name or its `s`/`es`/`ed`/`ing` form): File
    `new`, `create`, `print`, `save`, `open`, `properties`, `close`,
    `sign`, `export`; Edit `undo`, `redo`, `copy`, `paste`, `find`,
    `select`, `delete`, `trash`, `remove`, `clear` (D-verbs added
    `create`, and the four Edit verbs where macOS puts Delete, Move to
    Trash and Clear); View `zoom`, `sidebar`, `fullscreen`, `mode`,
    `continuous`, `dual`, `layout`. `sign-in`, `sign-out` and `sign-up`
    are no File verb (RB2-8).
  - The primary menu is the same from every source: the harvest's (a menu
    button with `primary` set shows it) and the gtk4-menus module's
    (marked `x-efny-role` = `app`) are both split by role item by item
    first (an item's action role, else its section's majority), and what
    has no role is the untitled menu above. Help's [New Window, Find in
    Page…, Print…] lands in File, [Previous Page, Next Page] and [All
    Help] in View, About Help in AppName, with or without the module.
    Rule 1 covers every item of the primary menu: before the split, the
    app-level commands nested in its submenus come out to a section of
    their own after its items, where dedupe takes each to its place, so
    one in a submenu the split gives a role (Help ▸ [Help, About]) still
    reaches AppName or Help, once (R4-3). A titled menu's nested items
    stay where the app put them. A primary menu made only of submenus (a
    menu bar folded into one button) gives each submenu as a menu of its
    own, as a menu bar does; a lazily served one, children unread (the
    module's), has no items to make a menu of nor actions to detect its
    role by, so it stays an entry of the untitled menu, placed with its
    section (R4-2). From the module, a nested submenu is lazy on focus:
    the other items of its section decide its place, not its unread
    children, so the module and the harvest agree on a submenu's label
    and place when its section decides it (the harvest also counts the
    submenu's own items), and its children are read when it opens.
  - A curated menu tagged `app` is the human's placement and still goes
    to AppName whole; so do loose top-level items (an old GTK app menu, a
    dbusmenu root holding items). Neither is rule 1.

  Each placed section follows the app's own items of
  that menu, set apart by separators, in the menu's app part: before the
  baseline items of File and View, after the baselines of Edit, Window
  and Help (RB2-6). `snake dump --placements` shows each decision
  offline.
  - The GTK3 locale lookup reads the app's `LANGUAGE`, `LC_ALL`,
    `LC_MESSAGES` and `LANG` from `/proc/<pid>/environ` and `gtk30.mo`
    under `/usr/share/locale-langpack` and `/usr/share/locale`. An app
    whose environment cannot be read (a Flatpak sandbox) or whose catalog
    is not on the host gets English "Menu" only.
  - The state vote (rule 4) sees radio choices everywhere, since their
    targets are in the menu, but a boolean toggle only where its state is
    known (RB2-2, open in `todo.md`): never offline (the harvest's `.ui`
    has no state, so `--placements` and step 4 give a toggle no vote), and
    for a GMenu source only in the frame built when a menu opens
    (DescribeAll runs on Open, not on Focus). GTK3 GtkMenu checkmarks are
    read; GTK3 popover toggles expose none. A section mixing toggles with
    one verb can land differently offline, on Focus and on Open.
- **Merge by role, not label.** A source's File goes into our File. Curated
  menus tag each menu with its role. For exported and harvested menus the
  role comes from the action names inside (`*.save`, `*.open` mean File),
  then from the label with mnemonic underscores stripped. Labels alone break
  for non-English users.
- **No duplicates.** An item appears once, in its standard place, matched
  by action name (an app's own About or Quit lands in AppName).
- The frame applies to every source, curated included, with no opt-out for
  now; a minimal frame for games can be added if one ever needs it.

### Menu resolution

One rule (Brandon, 2026-12-07): **a curated menu, if there is one, wins
over the automatic methods, which run only when there is none.** Curated
menus are not patches on top of automatic ones. Whichever source wins, it
fills the frame above rather than replacing the bar.

For the focused app, the first that applies wins:

1. **Curated menu**: the user's (`~/.config/escapefromny/menus/`), then the
   shipped one (`configs/`).
2. **The app's exported menu** (`org.gtk.Menus` or dbusmenu), when it has one.
   A GTK 4 app running the gtk4-menus module (GM1, 2026-12-20) arrives here
   too: the module exports the app's own menus as its menubar. Its
   top-level items carry `x-efny-source` = `gtk4-menus <version>`, which
   snake records as their provenance (an unmarked menu stays `gmenu`); the
   item from the app's primary (hamburger) menu also carries
   `x-efny-role` = `app`. Snake takes that as "this is the primary
   menu", exactly as the harvest's `primary`: it splits it by role item
   by item and places what has no role as an untitled menu (rule 1 per
   item, then the section vote; see the frame above). It never merges
   into AppName whole (gtk4-inject-r4 H; until then it did, like a
   curated `app` menu). The role counts only beside a valid source mark.
   A curated menu still wins.

   **An export with no items is no export** (gtk4-inject-r3 G2). An
   exporter must never leave an app worse off than the steps after it.
   For example, Yelp (Help) under the module exported an empty menubar,
   and snake showed only the standard menus where the harvest had good
   ones. So snake reads the export at this step, and when it has no items
   resolution goes on to step 3, exactly as if the app exported nothing.
   This applies to every exporter, marked or not, and snake logs it once
   per focus (`[resolve] the exported menu has no items: ...`). "No
   items" depends on the protocol, because each is read to a different
   depth and fills its menus differently:
   - **GMenuModel**: no leaf item at the top level or inside a top-level
     menu (sections count by their items). Titled menus that are empty,
     or hold only empty sections, are empty. A nested submenu entry
     inside a top-level menu counts as an item, and its contents are not
     read (decision D3, gtk4-inject-r3): it is a visible entry in that
     menu, so the menu is not empty; reading the nested groups too would
     cost the app more calls on every focus. So `File → [Recent (empty)]`
     wins step 2.
   - **dbusmenu**: no top-level item other than a separator. Qt and
     Electron often fill a menu only when it is about to show, so a
     titled menu with no children yet still counts as an item.

   The export is still watched, so a later fill (the module fills after
   the window maps) shows on the next refresh, driven by signals:
   - dbusmenu: by its `LayoutUpdated`, as for any dbusmenu app.
   - GMenuModel: GLib's exporter sends `org.gtk.Menus.Changed` only for
     groups a client subscribes to, and snake ends every read it makes.
     So while the focus has fallen through, snake holds one subscription
     (`Start` on group 0 and the groups it links, bounded) and matches
     `Changed` from that sender on that path. A change emits
     MenusChanged, and the extension's refetch reads the export again.
     If it now has items, step 2 wins and the subscription is ended
     (`End`). It is also ended when focus moves to another source, and
     a `Start` the app answers late is still ended. Groups linked only
     after the watch started are not subscribed; a change to group 0
     covers the module's refill, which rebuilds the whole top level.

   A fill can land after the read on focus and before the watch is in
   place, when no signal reaches snake. Each watch closes that gap
   itself, once, when it starts: the GMenuModel watch judges the menus
   its own `Start` replies carry, and the dbusmenu watch reads the layout
   once more after its signals are matched (one bounded call). Either
   emits MenusChanged if the export has items by then. A watch kept
   across focuses of the same export does not check again, so this is
   one refresh at most, not a poll.

   The reply does not ask the extension to retry (`source_empty`), as
   for an app with no export. It did at first, and that looped (review
   R-B, RB3-1): each retry starts new AT-SPI reads, and when those change
   the frame their MenusChanged refresh resets the extension's retry
   count, so an empty export over such a window refreshed the bar every
   2 s or so for as long as it kept the focus. Snake no longer sends
   `source_empty` at all; the extension still retries a reply with no
   items.
3. **GTK3 in-tree menus** through AT-SPI (F4): labels, structure, enabled
   state and activation, all live.
4. **GTK4 harvest** (F3) placed by the generic layout table (L1), with
   actions and enabled state live through AT-SPI (F2).
5. **Standard app menu** from the DescribeAll name table (S1), plus the
   existing default File/Edit/View menus with keystrokes.

### Items and sources

Every item, curated or automatic, has a label, an optional accelerator and
an ordered list of **sources**; snake uses the first one that is available
and enabled:
1. an exported GTK action (`org.gtk.Actions`, also gives state);
2. a window action through AT-SPI (GTK4, F2);
3. a GTK3 menu node through AT-SPI (F4);
4. a keystroke;
5. `url` or `exec` (existing config actions).

So a curated item that names an action still gets live enabled state and
real activation, and falls back to its keystroke where the action is
missing. Automatic items carry provenance (resource path and app version,
AT-SPI, name table) for debugging.

### Runtime flow

- **On focus**: map the Meta.Window to its AT-SPI application and frame (by
  pid and app id), and resolve the menu by the rule above. A GTK4 harvest
  comes from the cache, or is done now and cached.
- **On menu open**: read the frame's action list (GTK4) or the menu nodes
  (GTK3) once, and grey out items whose source is absent. Prefetching on
  focus is an optional latency optimization.
- **On activate**: call the chosen source. No keystroke when a real action
  exists.
- No background scanning. The only cache is the harvest, keyed on the app
  binary's identity (path + mtime or build ID).

### Safety

- Never expose an app's whole action list. Automatic menus show only what
  the app's own menu `.ui` defines plus what the layout table (L1) and the
  name table (S1) allow by name. Destructive or selection-dependent actions seen in
  the spikes (`app.kill`, `kill-app-process`, `power-off`, `format-disk`,
  `treeview-trash`, `view.delete-permanently-shortcut`) never appear unless
  the app's own menu puts them there.
- Never switch accessibility on, globally or per app. Chromium and Electron
  get curated menus.

### Placement

The logic lives in the daemon, per the EscapeFromNY design rationale: the
extension stays a thin renderer that GNOME Shell rewrites can only break
in one place.

## Work items

### P0: spikes (no product code)

- [x] P0.1 Enabled state through AT-SPI (F2).
- [ ] P0.2 Does `page.*` act on the focused tab when the window is really
  focused? Over ssh (frame not active, no focused node) `page.move-left`
  returned true and moved nothing, while `win.close-current-page` followed
  the current page. Retest with a window focused by a person or computer use.
- [x] P0.3 GTK3 menu clicks through AT-SPI (F4).
- [ ] P0.4 Where Rust apps (Loupe) keep their resources, and how to read them.
- [x] ~~P0.5 Electron accessibility cost~~: dropped; Electron uses curated
  menus (2026-12-08).
- [ ] P0.6 Time the frame action-list call and a `do_action` alone.

### D1: split the daemon's large files (before H1 and A1)

Decision (Brandon, 2026-12-08): the daemon stays on tokio for now. Its
large files are split first, so the new work lands in small modules:
`src/main.rs` (1600+ lines) and `src/config.rs` (1173 lines) become modules
of about 300 lines or fewer each.

- A pure move: no behaviour change, the existing 77 tests pass unchanged
  in substance.
- Done before any other work item touches these files.

### M1: menu resolution and curated format

- Resolution in the order above, curated menus whole.
- Curated format: a complete menu whose items list sources in order
  (action name, keystroke, url, exec). Convert the existing `configs/` JSON.
- Tests: resolution order, user-over-shipped precedence, source fallback,
  conversion of every shipped config.

### H1: resource harvester

- Find the app binary from its `.desktop` file, read its gresources, parse
  GtkBuilder `<menu>` definitions (sections, submenus, label, action,
  target, accel) and the shortcuts dialog.
- Draft a menu definition; match accelerators by normalized title.
- Cache drafts per binary identity under `~/.cache/escapefromny`.
- CLI to dump what the automatic methods build for an app, as a starting
  point for writing a curated menu.
- Tests against fixture `.ui` files and a fixture gresource.

### K1: menu bar frame

- The fixed frame, its baselines, role merging, the AppName and Window
  split, and dedupe by action name, as described under Design.
- Every source (M1's resolution) feeds the frame, so K1 sits under
  everything else.
- Tests: frame order with and without app menus; baselines present for an
  app with no menus; role merging by actions, by label, and for non-English
  labels; dedupe of About and Quit; window management under Window.

### L1: generic layout table

The app's own GTK4 menu is a hamburger menu (Text Editor: 11 items), while
its window exposes many more actions (35) and its shortcuts dialog lists
more still (51). L1 places the rest into File / Edit / View / Window by
action name and shortcut title (undo, redo, cut, copy, paste, select all
under Edit; zoom and fullscreen under View; tab and window actions under
Window), into the K1 frame, as an allowlist: anything it does not name stays
out.

- Tests: placement for the spike apps' action lists; unknown actions
  excluded.

### A1: AT-SPI client in snake

- Connect to the accessibility bus (`org.a11y.Bus.GetAddress`) with zbus.
- Map a Meta.Window to its AT-SPI frame.
- List frame actions; activate by name.
- Tests against a fixture GTK4 app on a private session and a11y bus.

### G1: GTK3 menus

- Read prebuilt menu nodes (labels, mnemonics, enabled) and click them.
- Map them onto the menu model.

### S1: state and the standard app menu

- Use DescribeAll for checkmarks and radio state where the action is
  exported.
- Standard app menu from an allowlist name table: about, preferences,
  keyboard shortcuts (`app.shortcuts` / `win.show-help-overlay`), help, new
  window, close, quit, undo, redo, new tab.

### E1: Electron, Chromium and the rest

- Curated menus are the only source for Electron and Chromium apps (and
  games), filling the K1 frame. Their items use keystrokes, `url` and `exec`.
- Ship curated menus for the Electron apps in daily use first.

### GM1: gtk4-menus GIO module (added 2026-12-20)

Approved by Brandon, 2026-12-20 (the exception under Why). Delivered on
branch `tester/gtk4-inject-spike` by loop gtk4-inject-r1;
design in `crates/gtk4-menus/README.md`.

- [x] P2-1: `crates/gtk4-menus`, a GIO module (`libefnygtk4menus.so`, no
  dependencies, GTK 4 by dlsym, never linked). The kill switch and an
  exe/argv0 denylist (gnome-shell, mutter, gsd-*, portals, goa-*, ibus
  and other session services) are checked first at load; a process that
  does not pass gets nothing else. At the first `window-added` of a
  GtkApplicationWindow, before realize, it sets an empty menubar
  (show-menubar FALSE on the app's windows), then fills it after map from
  the window's menu buttons and popover menus, refilling when they
  change. Actions D-Bus cannot reach get `win.efny.<action>` proxies that
  activate the original from the widget that owns the menu. An app with
  its own menubar is left alone. Every entry point and callback runs
  under `catch_unwind`.
- [x] P2-2: marker `x-efny-source` = `gtk4-menus <version>` on every
  top-level item; snake records it as provenance on each item and in the
  focus log line, not in `snake dump` (which reads no bus; see the
  limitation below). Leaving `snake dump` out of P2-2's acceptance is
  pending acceptance by Brandon (review finding RB-7).
- [x] P2-3: labels and dedupe: one top-level item per distinct model; the
  primary menu is labelled with the app's name (`.desktop` Name first)
  and marked `x-efny-role` = `app`, which snake merged into AppName.
  Changed in gtk4-inject-r4 H: the mark only says "the primary menu";
  snake places it item by item as the harvest's primary menu (only About,
  Preferences and Quit go to AppName, Shortcuts and Help to Help).
- [x] P2-4: proxy state (decided): the module never builds a popover; a
  proxy mirrors the menu item GTK built for it, matched by label.
- [x] P2-5 (snake, independent): GMenuModel items keep their `target`, so
  radios (Calculator's `win.mode`) show one checked item and activate with
  their parameter.
- [x] P2-6: install option, off by default: `sh install/install.sh install
  --with-gtk4-menus` installs the module to
  `/usr/local/lib/escapefromny/gio-modules/` and writes
  `~/.config/environment.d/60-escapefromny-gtk4-menus.conf`
  (`GIO_EXTRA_MODULES`, always prepended to any value set elsewhere),
  effective once all the user's sessions have ended (or after a reboot;
  with linger, after a reboot); `--without-gtk4-menus` and uninstall
  remove both. A plain install leaves the option off when the module is
  there without its env file (turned off by hand, as the TTY recovery
  does). Kill switch:
  `EFNY_GTK4_MENUS=0` in an app's environment, or the file
  `~/.config/escapefromny/gtk4-menus.disabled` (under `$XDG_CONFIG_HOME`).
  TTY recovery is in `install/README.md`.

Limitations:
- Startup export only. GTK sends the menubar path to Mutter once, at
  realize, so the menubar must be set before the window realizes; a window
  realized before the module loaded is not exported.
- A proxied check or radio item is stateless (it activates but shows no
  tick) until a matching popover menu item exists, or when two actions
  share its label in one menu; proxied radios with a target stay
  stateless.
- Flatpak and snap apps are out of scope: the sandbox has neither the
  session's `GIO_EXTRA_MODULES` nor the module.
- `snake dump` shows no gtk4-menus provenance: it reads files only and
  never connects to a bus, so it never sees an exported menu.

## Phase 2: accelerators and cabbie (added 2026-12-08)

Found in the first live test of the phase 1 branches on devpc. Frame items
(Quit, Close Window, Hide, Minimize) show no accelerator, nor do many
automatic items whose apps do have one. And with cabbie running, the
accelerator shown is not the key the user presses: the bar says Ctrl+W
where the user's hand types Cmd+W.

### X1: accelerators on items

Show an accelerator only when snake knows it works. A wrong accelerator is
worse than none. Sources, in this order:
1. The app's own: an exported menu's `accel`, the harvested `.ui` and
   shortcuts dialog (H1), the GTK3 node's key binding over AT-SPI (G1).
   Curated menus give their own.
2. Builtins the shell runs (Hide, Hide Others, Minimize, the Window menu):
   the shell owns these, so their keys are safe to show.
3. Conventional keys (Ctrl+Q, Ctrl+W, Ctrl+C/X/V/Z, Ctrl+N/O/S) only on
   items whose source *is* that keystroke (A1-11 keystroke fallback, curated
   keystroke items). Never on an item backed by an action, where the
   conventional key is a guess.

Electron and Chromium give nothing here; their accelerators come from E1's
curated menus.

### C1: show the key cabbie makes, not the one the app hears

- cabbie stays the only owner of its mapping. snake never parses cabbie's
  keymaps: two daemons reading the same files drift.
- cabbie gains a read-only method on `com.escapefromny.cabbie1`, roughly
  `DisplayChords(app_id, wm_class, accels as) -> as`: for each accelerator
  the app listens for, the physical chord that cabbie turns into it for this
  app right now (contexts, features, modmaps and per-app keymaps applied),
  or empty when no chord does. cabbie already knows the focused app
  (`SetFocus`).
- snake asks per frame render, caches per (app, cabbie generation), and
  drops the cache on cabbie's `StatusChanged` and config reloads, then sends
  `MenusChanged` so the bar redraws. Toggling cabbie flips the bar.
- No cabbie on the bus, cabbie disabled, or no reverse match: show the raw
  accelerator, which is then really what the user presses.
- Mac glyphs (⌃ ⌥ ⇧ ⌘, in that order) when the chord came from cabbie;
  the current text form otherwise.
- Tests: a reverse-lookup table built from cabbie's real `defaults/`
  (terminals, where Cmd+C is not Ctrl+C; the sigint preventer; editors;
  file managers), many-to-one mappings (pick the Cmd chord), and an app
  with a per-app exception.
- cabbie side is a compatible feature: a patch bump on the 0.1 line per the
  versioning rules, landing after cabbie 0.1.1 is merged.

### B1: live-test bug intake

Bugs from Brandon's live test on devpc, one item each, added as he reports
them. Known so far:
- Electron apps (Claude) get the baseline frame only. Expected until E1.
- B1-2, launch gap: launching from the dash or overview takes focus off
  every window, so the bar clears and stays empty until the new window
  maps (seconds for Chrome and Claude), then fills about 250 ms later.
  Fix: on `Shell.AppSystem` `app-state-changed` to STARTING, and on any
  switch to a different app, the extension draws the app's name and File,
  Edit, View, Window, Help at once, with no daemon round trip. Those menus
  open to one disabled "Loading..." row until the window exists. The real
  reply replaces them in place. Also check whether snake's ~250 ms before
  the first reply is a fixed budget it can send early and refine with
  `MenusChanged`. Confirmed in the live test: once the window is up the
  bar always fills, so the gap is the launch only.
- B1-3, overview: the bar's menus stay visible while the overview is up.
  Fix: hide the AppName menu and the app's menus on `Main.overview`
  `showing`, closing any open menu, and restore them on `hidden` from the
  last drawn reply without asking the daemon again.
- B1-4, guessed keystrokes: Warp (Rust, no GTK, no AT-SPI app) gets the
  standard frame, whose Help has Keyboard Shortcuts as a baseline keystroke
  item, `<Primary>question` (frame/keys.rs). Clicking it never reaches the
  daemon: the shell sends Ctrl+? straight to Warp, which does not bind it,
  so nothing happens. cabbie is not involved (the shell's virtual keyboard
  is below cabbie's grab). This is X1's rule broken by K1: a GTK
  convention shown as fact for an app snake knows nothing about. Fix with
  X1: a baseline Keys item appears only when the app is known to use that
  convention (GTK/libadwaita apps, curated menus, or the key found in the
  app's own resources); otherwise it is left out. Also: the bar shows the
  key as "question"; accel.ts needs display names for punctuation keysyms
  (question, slash, comma, period, bracketleft, ...), and the keystroke
  sender must be checked to send Shift for keysyms on the shifted level.
  Ruling (Brandon, 2026-12-08): the frame no longer has a baseline
  Keyboard Shortcuts item; the menus show the shortcuts themselves. An
  app's own shortcuts window still appears in Help when the app really
  has it (matched by action: `app.shortcuts`, `win.show-help-overlay`),
  never as a keystroke guess.
  Ruling (Brandon, 2026-12-08), empty frame menus: File, Edit and Help
  always stay on the bar so it never shifts. Where the shell itself can
  perform a command for any window without guessing an app keystroke,
  the frame adds it as a shell builtin, like the App and Window
  builtins: at minimum File → Close Window run by the shell
  (`meta_window.delete` with the current event time), with no
  accelerator shown unless one is known per X1. Nothing that needs the
  app's cooperation. A frame menu that still has no items opens to a
  single disabled "No Items" row.
- B1-5, Mac keys out of the App menu (Brandon, 2026-12-08): the App menu
  is about the focused app, and cabbie's switch is system-wide. Remove the
  "Mac keys" submenu from the App menu. Add a "Mac keys" Quick Settings
  tile (a `QuickMenuToggle`): clicking toggles `SetEnabled` with the same
  persisted preference and re-apply on `NameOwnerChanged`; its menu holds
  the feature flags, `capslock_mode` and `option_chars` (the old
  submenu's model, `cabbie/status.ts`). Full settings stay in the
  extension's preferences. Add a toggle keybinding setting, unbound by
  default. keys.md updated to match.
- B1-6, harvest drops menus (Brandon, 2026-12-08): for Nautilus snake
  harvests 12 menus but resolves from 1 (`[resolve] harvest: 1 menus,
  AT-SPI 60 actions` in snake's journal). Items in Nautilus's hamburger
  (primary) menu, such as New Window, New Tab, Show Hidden Files and
  Undo/Redo, are not on the bar at all. Find the cause (selection in H1
  or resolve, the L1 table, filtering by AT-SPI availability, or other),
  record it, and fix so an app's harvested primary menu items are placed
  into the frame (File, Edit, View, app menus) per L1. Check against
  several installed GTK4 apps (Nautilus, Text Editor, Settings, Loupe,
  Papers) read-only with the harvest tooling, never by launching apps on
  the desktop.
- B1-7, app accelerators missing (Brandon, 2026-12-08): GTK4 apps set
  most accelerators at runtime (`gtk_application_set_accels_for_action`),
  not in `.ui` files, so harvested items (Preferences, Undo/Redo, Close)
  show no key. Nautilus binds Ctrl+W to its own close action, but File
  shows the shell's Close Window builtin with no key instead of
  Nautilus's item with ⌘W. Use every honest source of an app's
  action-to-accelerator map that needs neither the app's cooperation nor
  accessibility switched on (shortcuts window `.ui` with action name and
  accelerator, menu model accel attributes, AT-SPI key bindings on the
  live actions, builder files, others found), keeping only reliable ones.
  When the app has its own item for a frame command (close window, quit,
  preferences, undo), prefer it over the shell builtin so its real key
  shows. X1 stands: never show a key not known to work.
  Ruling (Brandon, 2026-12-08), after research found that runtime keys are
  exported by nothing and are readable only from the app's opened UI: an
  accelerator table keyed by app id + binary build-id, as a generic
  mechanism. No app-specific code paths: snake applies the honest static
  sources (menu accel attributes, GtkShortcut bindings, dialog keys by
  action or title, the AdwApplication Ctrl+? rule) to every app and
  consults the table for any app with an entry. The probe is a generic
  snake subcommand for any GTK4/libadwaita app in the headless harness;
  it takes the app id and writes an entry; nothing in it names an app.
  Tables are data: the format lives with the curated menus in the configs
  repo, versioned and validated by tests, to ship later through the
  configs data repo's signed updates (monorepo plan). First data: the
  apps already tested (Nautilus, Text Editor, Settings, Loupe, Papers).
  A stale or missing build-id gives no table keys, only the static
  sources. snake never runs the probe on its own.
- B1-8, Mac command keybindings (Brandon, 2026-12-08): the extension
  registers its own shell keybindings (keys in its GSettings schema,
  defaults colliding with nothing in GNOME's defaults) for Quit App, Hide
  App and Hide Others, running the same shell actions as those menu
  builtins, and the builtins show those bindings through cabbie's
  DisplayChords. cabbie's GNOME keymaps map Cmd-Q, Cmd-H and
  Option-Cmd-H to those bindings instead of Alt-F4 (close window) and
  Super-H (minimize). Cmd-W keeps going to the app (Ctrl-W closes tabs).
  Decide Minimize's key (macOS: Cmd-M). Terminals, editors and remote or
  VM contexts keep their mappings. Without the extension the bindings do
  nothing (accepted).
- B1-9, screenshot (Brandon, 2026-12-08): Shift-Cmd-4 opens GNOME's
  screenshot UI (Print, which starts in area selection) instead of
  Alt-Print (window screenshot, which looked like a full-screen grab).
  Same for KDE where its equivalent applies; Shift-Cmd-3 (full screen)
  and Shift-Cmd-5 (UI) stay.
- B1-10, Print named SYSRQ (Brandon, 2026-12-08): DisplayChords names the
  Print key SYSRQ (they share a key). Answer with the name of the key
  labelled Print; tests.
- B1-11, App menu keys (Brandon, 2026-12-08): with B1-7 and B1-8 the App
  menu shows ⌘, for Preferences where the app has it, ⌘H Hide, ⌥⌘H Hide
  Others and ⌘Q Quit. Verified from snake's JSON for Nautilus and Text
  Editor through the headless harness or snake's frame output in tests,
  not on the desktop.
- B1-12, frame first (Brandon, 2026-12-09): switching Zed → Nautilus,
  Nautilus's window gets focus and the menu bar shows up a beat later;
  switching to Zed is instant. snake's journal for one refocus of
  Nautilus: `[focus]` at 11:12:49.350, harvest from cache in under 1 ms,
  the GTK3 reader 0 menus / 102 nodes in 108 ms, the AT-SPI walk 181
  nodes / 60 actions in 226 ms, `[frame] sent` at .583, about 233 ms
  after focus. Zed (no AT-SPI app) gets the standard menu in about 1 ms.
  Resolution waits for the AT-SPI reads though the harvest and the
  accelerator table already give the full menu. Fix: on FocusChanged,
  send the frame as soon as the non-AT-SPI sources (curated, harvest,
  accelerator tables, standard) can build it; when the AT-SPI reads land,
  send the updated frame through the late-read path (`late_reads`,
  `FocusRead::Late`) only if it differs. Enabled state and AT-SPI-only
  items arrive with the update. Never send an update for a focus that is
  no longer current. No regression in menu-open reads, activation, the
  A1-10 wait for the window to be active, the B1-2 placeholder or the
  overview hiding.
- B1-13, refocus reuses the cached walk (Brandon, 2026-12-09):
  `AtspiClient::focus_in` drops the window's cache entry and walks the
  whole frame on every focus. On focus of a window already in the cache,
  answer from the cached nodes (the GetActions re-read, about 17 ms for
  Nautilus) and walk again in the background to find nodes created since
  (new tabs, search bars built on demand, new documents: the reason the
  walk exists). A failed cached read drops the entry and walks, as today.
  A window's first focus still walks.
- B1-14, GTK3 reader only where it can apply (Brandon, 2026-12-09): the
  G1 GTK3 menu reader ran on Nautilus (GTK4) for 108 ms and found 0
  menus. Do not run it for apps whose binary is GTK4, decided generically
  (from what the harvest already knows of the binary's toolkit and linked
  libraries; no per-app lists). Keep it for GTK3 apps.
- B1-15, app name (Brandon, 2026-12-09): on the same switch the bar
  showed "Files" (the extension's B1-2 placeholder, from the .desktop
  Name) then "Nautilus": no `names.json` is installed, so snake fell back
  to the last segment of the app id. snake's name: the `names.json`
  override (user, then shipped), else the app's .desktop Name, localized
  the way GNOME and the extension's placeholder read it, else the app id
  fallback for apps with no .desktop. The placeholder and snake agree.
- B1-16, install the configs data (Brandon, 2026-12-09): nothing installs
  `configs/menus` (curated menus, `names.json`) or `configs/accels`, so
  the shipped directories snake reads (`/usr/share/escapefromny/menus`,
  `/usr/share/escapefromny/accels`) do not exist on devpc (only cabbie's
  `keys/` does). snake's installer
  (`install/install.sh`, its dry run, uninstall, README and tests)
  installs them from a configs checkout given by environment or argument,
  with the same atomic swap cabbie's installer uses for its keys. The
  user's overrides in `~/.config/escapefromny` are never touched.
- B1-17, placeholder name from names.json (Brandon, 2026-12-09):
  launching Chrome, the bar shows "Google Chrome" (the placeholder's
  .desktop Name) and then "Chrome" (snake's `names.json` rename). snake
  serves the merged overrides as the property `DisplayNames` (a{ss}, app
  id lowercased → name, user entries over shipped) from the same reader
  its app name uses, read again on every FocusChanged (snake watches no
  files) and announced with PropertiesChanged when they change. The
  extension reads it when snake appears on the bus, keeps it, replaces it
  on PropertiesChanged and drops it when snake leaves. The placeholder's
  name: the override for the app (a launch by its desktop id, a focused
  window by the id snake gets), else the .desktop Name. No D-Bus call at
  launch time; window-backed apps still get no placeholder; without snake
  nothing changes.

## Out of scope

- GTK module plumbing (dropped, see Why), except the opt-in gtk4-menus
  GIO module for GTK 4 (GM1, approved by Brandon, 2026-12-20).
- Scraping arbitrary in-window widgets that are not menus.
- Renderers for other desktops.

## Open questions

- P0.2: tab-scoped actions on a really focused window.
- C1: does cabbie emit `StatusChanged` on a config reload, or does it
  need a generation number in `Status`?
- C1: chord display when cabbie maps several chords to one accelerator in
  a way the Cmd-first rule does not settle.
- How much the layout table (L1) should place before a curated menu is the
  better answer for an app.
