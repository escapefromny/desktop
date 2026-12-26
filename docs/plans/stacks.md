# Plan: Stacks in the EscapeFromNY dock

Status: approved (Brandon, 2026-12-12)
Owner: Brandon Sneed
Base: extension `master` @ 2255caf (the dock after runs dock-r1 and dock-r2),
meta repo `master` @ 41c83c9
Date: 2026-12-12

## Objective

Folders sit in the dock as Stacks, the way they do on a Mac: a tile after the
separator, next to the Trash, that opens the folder's contents as a fan, a
grid or a list. Clicking an item opens it. Each stack can be sorted and shown
the way the user picks from its right-click menu.

## Why

- The dock plan listed Stacks as "later". Brandon's own Mac dock keeps
  Applications and Downloads as stacks (screenshots, 2026-12-12), and the
  Downloads fan is one of the dock behaviours a Mac user reaches for daily.
- Without them, the only way to a fresh download from the dock is opening
  Files and navigating.

## Settings

Per stack, from the stack's right-click menu (macOS puts the same choices
there):

| Setting | Values | Default |
|---|---|---|
| Sort by | Name, Date Modified, Date Created, Kind | Downloads: Date Created; other folders: Name |
| Order | Ascending, Descending (Brandon, 2026-12-12: "forward or reverse"; not on macOS) | Dates: newest first; Name and Kind: A to Z |
| Display as | Folder, Stack | Downloads: Stack; other folders: Folder |
| View content as | Fan, Grid, List (no Automatic: Brandon, 2026-12-12) | Downloads: Fan; other folders: Grid |

Dock-wide, in the Dock preferences tab, a "Stacks" group:
- **Show Applications stack** (on/off, default on; Brandon, 2026-12-12): a
  virtual stack of the installed apps (see "Applications stack" below).
- The folder stacks in dock order, with Add (a folder chooser), Remove and
  reorder. The default set is Downloads (the XDG download dir), as on a fresh
  Mac.

The folder stacks are kept in one key, e.g. `dock-stacks`, an array of
entries (folder path plus the four choices above); the Applications stack's
choices in their own keys.

Notes:
- **Date Created** is the file's birth time (`time::created`) where the
  filesystem records it; where it does not, it falls back to modification
  time (Brandon, 2026-12-12: creation time is fine). macOS's "Date Added"
  has no Linux equivalent and is not offered.
- Size is not a sort field (macOS has none either). macOS's Automatic view
  is left out.
- **Display as Stack** draws the first few items (in the stack's sort order)
  piled on the tile; **Folder** draws the folder's own icon (themed for XDG
  folders: `folder-download`, `folder-documents` and so on).

## Behaviour (macOS parity, not configurable)

- Stack tiles come after the dock's separator, before the Trash. They take
  part in magnification, hover labels (the folder name), autohide holds and
  the overview like any other tile.
- Click: opens the view. Clicking the tile again, pressing Escape or clicking
  outside closes it. A stack open is a hold (autohide does not hide the
  dock), and the dock stays live meanwhile: magnification follows the
  pointer along the dock as with no view open and relaxes to rest when the
  pointer leaves it (up into the view, say). The view stays where it
  opened, beside the tile as magnified at the click, and does not move as
  the dock magnifies under it. Clicks still belong to the view: a press
  outside it closes it (DK-57, replacing DK-52).
- **Fan:** items arc up from the tile, newest (first in sort order) nearest
  the dock, each with its name in a pill; at most 13 items, as macOS
  (Brandon, 2026-12-12), kept in the tuning table; "Open in Files" at the
  top, and a "N more in Files" or expand control when the folder holds more.
- **Grid:** a scrolling panel with a pointer down to the tile, the folder's
  name at the top, "Open in Files" at the bottom. Clicking a subfolder opens
  it inside the grid with a back control, as macOS does.
- **List:** a popup menu of items with icons; subfolders open as submenus.
- Clicking an item opens it with its default app
  (`Gio.AppInfo.launch_default_for_uri_async`). "Open in Files" shows the
  folder in the file manager (`org.freedesktop.FileManager1`).
- Icons: the cached thumbnail where one exists (`thumbnail::path`), else the
  themed icon for the content type. The dock never generates thumbnails.
- Hidden files are left out. Symlinks are followed for display and opened as
  their target.
- The stack follows its folder live (file monitor), with changes coalesced so
  a file being written (a download in progress) does not rebuild the stack on
  every write.
- A folder that is missing or unreadable keeps its tile, shown dimmed, and
  its view says why; nothing is removed from the user's list on its own.
- Right-click menu, laid out as macOS's (screenshot, 2026-12-12): "Sort by"
  (radio items), "Order", "Display as", "View content as", each a titled
  section with a check on the current choice; then an "Options" submenu with
  Remove from Dock and Show in Files; then Open "<folder name>".

### Applications stack
- A stack of the installed apps (`Shell.AppSystem`, apps that should show in
  menus), first in the stacks section, shown with an applications folder
  icon (themed `folder` with an applications emblem, or the theme's
  `applications-*` folder icon if one exists).
- Sort by Name only (apps have no meaningful dates); Order, Display as and
  View content as work as for folders. Default: Folder, Grid, A to Z.
- Clicking an app launches it (as a dock click on a stopped app). It is not
  a folder: its menu has no Open item, and its views end with no Open
  control when every app shows; when a view cannot show every app, a
  "N more in Applications" control opens the app grid (DK-51). Its Options
  submenu has Remove from Dock only, which turns the preferences switch off.
- It follows installs and removals live (the app system's
  `installed-changed`).

## Work items

### P0: spikes (no product code)
- P0.1 Measure the macOS fan and grid: record Brandon's Mac at full frame
  rate opening and closing a Downloads stack in Fan and Grid views, with few
  and many items. Fit the fan's arc (angle per item, spacing, growth), the
  grid's columns and panel size,
  and the open/close timing and easing, as dock spike P0.2 did for
  magnification.
- P0.2 Shell pieces: popup anchoring for a dock tile on each screen edge
  (BoxPointer or our own actor), keyboard focus and Escape, the file monitor
  and coalescing, `time::created` availability on devpc's filesystems,
  `thumbnail::path` for cached thumbnails, and enumeration cost for a large
  folder (Downloads with thousands of files). List every shell API used with
  its upgrade risk, against DK-3/DK-25.

### S1: stack model and settings
The `dock-stacks` key and the Applications stack keys, sorting (every field,
both orders, with the creation time fallback), the coalescing rule, all as
pure logic with node tests.

### S2: stack tiles
Tiles after the separator, Folder and Stack display, live updates, missing
folders, labels, magnification, holds. Default Downloads stack on first run.

### S3: grid view
### S4: fan view
Implements P0.1's fitted open and P0.4's close (the open played backward:
185 ms folder, 150 ms stack; DK-53) with their constants in the tuning table.
### S5: list view
### S6: right-click menu
### S7: preferences
The Stacks group on the Dock tab: the Show Applications stack switch, then
the folder list with Add (folder chooser), Remove, reorder.
### S8: Applications stack
The virtual stack above: model, live updates, launching, its menu.

## Out of scope

- Dragging: no dragging items out of a stack, no dropping files onto a stack,
  no dragging folders onto the dock to add them (Brandon, 2026-12-12). Stacks
  are added in preferences.
- Bouncing the Downloads stack when a download finishes (Brandon,
  2026-12-12: skip).
- macOS's Automatic view and Date Added sort.
- Stacks on the desktop, smart folders or saved searches.
- Generating thumbnails.

## Open questions

None.
