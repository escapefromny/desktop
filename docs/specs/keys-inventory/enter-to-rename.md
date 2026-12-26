# Enter-to-rename

In Finder, Enter renames the selected item. File managers on Linux open it
instead, so in file managers Enter sends F2 (rename). That breaks every
place where Enter must confirm something: the name of a new folder, a
location typed into the path bar, a search. A boolean state variable tracks
which of the two Enter should be.

## The variable

`enter_rename`, boolean, default `true`, `reset = "app_change"`.

- `true`: Enter in a file manager sends F2.
- `false`: Enter sends Enter.

Declared in `settings.toml` (keys.md, State):

```
[state.enter_rename]
type = "bool"
default = true
reset = "app_change"
```

## What changes it

Rows that write it, all listed in their own sections:

| Action | Value | Where |
|---|---|---|
| Enter in a file manager | toggles: F2 then false, or Enter then true | `fm.general` (`latch … then=toggle`) |
| New folder (Shift-Cmd-N) | false, so the name can be confirmed | `fm.general` and the Dolphin, Krusader and SpaceFM sections |
| Go to location (Cmd-L), find (Cmd-F), Shift-Cmd-Space | false | `fm.general` |
| Move to trash in Nemo (Cmd-Backspace) | false | `fm.nemo` |
| Escape, open (Cmd-Down), enclosing folder (Cmd-Up) | true | `fm.general` |
| Cmd-W in a preference window | true | `dialogs.*` |
| App switching (Cmd-Tab, Cmd-Grave and their Shift forms), Ctrl-Tab tab switching, and Option-Tab tab switching on Chromebook and IBM keyboards | true | `gui.*` |
| Cmd-Space (launcher) on every desktop | true | `desktops.*`, `gui.all-apps` |

Cmd-Left and Cmd-Right read it without changing it (`then=keep`): with it
true they go back and forward in history, with it false (while a name or
path is being typed) they move to the start or end of the line.

## Dialogs where Enter stays Enter

Some file-manager windows are dialogs where Enter must confirm whatever the
variable says. They have their own sections ahead of `fm.general` that map
Enter to Enter:

- Dolphin dialogs, by title (`@dolphin_enter_is_enter`, `fm.dolphin-dialogs`),
- the Nautilus Create Archive window (`fm.nautilus-archive`),
- the SpaceFM Find Files window (`fm.spacefm-find`).

Open and Save dialogs are not file-manager windows, so Enter there is never
touched; their section (`fm.xdg-dialogs`) only adds Cmd-Down for open.

## Reset

- The source resets the variable to `true` on the first key press after
  focus moves to a different app, and on every key press outside a file
  manager. cabbie's `reset = "app_change"` resets it when the focused
  wm_class changes. The two differ only when the user switches away from a
  file manager and back with no key pressed in between: the source keeps the
  value, cabbie resets it (README.md, D5). `enter-to-rename/app-change`
  tests cabbie's behavior.
- Its feature flag, `enter_to_rename`, is declared in the source but no
  rule tests it; turning it off changes nothing there (gaps.md S2).
  cabbie keeps parity: the flag is declared like every other feature and
  no `when` tests it. Making it gate the Enter row would be a behavior
  change that keys-defaults.md's intentional divergences do not include.

## Tests

`enter-to-rename/new-folder`: in `org.gnome.Nautilus`, Enter → F2;
Shift-Cmd-N → Ctrl-Shift-N; Enter → Enter; Enter → F2.
`enter-to-rename/app-change`: Shift-Cmd-N in Nautilus, focus `org.gnome.Calculator`,
focus Nautilus, Enter → F2.
`enter-to-rename/history`: in Nautilus, Cmd-Left → Alt-Left; Cmd-L, then
Cmd-Left → Home.
`enter-to-rename/flag-off`: with `features_off = ["enter_to_rename"]`, in
`org.gnome.Nautilus`, Enter → `F2`, the same as with the flag on.
