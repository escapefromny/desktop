# efnyui

What EscapeFromNY's own programs share on the screen, so that it looks and
behaves the same in each. A gpui library; no program of its own.

| Module | What |
|---|---|
| `menu` | menus as on macOS: rows, flyouts, tracking by pointer and keyboard, the blink and fade, and the popup they are drawn in |
| `theme` | the colours everything is drawn in, which are the desktop's |
| `style`, `art`, `assets` | the sizes and pictures those are made of |
| `geometry` | points and rectangles |
| `buttons` | the buttons of a window that draws its own title bar, where the desktop has them and as the extension has GTK draw them |
| `app_menu` | the menus a program gives gpui, behind one button in its title bar, for where no menu bar shows them |
| `keys` | how a shortcut is written |
| `thrift` | keeps a gpui program's memory small |

The menu bar (`crates/menubar`), the dock (`crates/dock`) and Settings
(`crates/settings`) use it.

## Colours

No colour is written into what draws. A program calls `theme::answer` first of
all in `main` and `theme::follow` once as it starts, and draws with
`Theme::get`; when the desktop changes, every window is drawn again.
`Theme::app` has what a program's own windows are made of. On Linux the desktop
portal says what is set and when that changes, and the colours come from:

| Desktop | Colours |
|---|---|
| GNOME | the installed libadwaita, as in GNOME's own apps: a distribution's colours and the user's `gtk.css` are in them |
| KDE | its colour scheme's, with the accent; Breeze's until a scheme is chosen |
| any other with a portal | as GNOME's |
| one without libadwaita 1.6 | those of libadwaita's documentation, with the accent and contrast that are set |
| macOS | AppKit's own, for the appearance and accent that are set. Not yet tried on a Mac |
| none of these | dark, as GNOME's |

Only libadwaita knows what it draws in, and it comes with all of GTK. So
`follow` starts the program once more, as `<program> --efnyui-colours`: `answer`
loads it there, prints the colours and ends, in about a tenth of a second
(`src/theme/libadwaita.rs`). That is done again when the portal says that
something changed. To see what it says, run that by hand.

The bar lets the wallpaper through (`crates/menubar/src/ui/look.rs`), and the dock has see-through ones made of these (`crates/dock/src/stack/glass.rs`).

## Menus

Not on macOS yet: gpui has no popups there that belong to a window, so `view::open`
fails. `app_menu` needs none: it draws the menu in the program's own window,
which also works on X11. A program makes an `AppMenu` for each window, has
`app_menu::button` make one of its own buttons the menu's, and gives gpui
`assets::Assets`.

A program says what choosing a row does with a type of its own, which
implements `menu::rows::Acts`, and has a `menu::host::Host`:

- `menus` and `menus_mut` give its `Menus`: the `Track`, with the titles that
  menus belong to (a word on the bar, an icon on the dock), and the font;
- `perform` does what was chosen;
- `fetch` gets a submenu's rows, if they are not there from the start.

`menu::view::open` opens the popup, and `Host::opened` is told once it is up.
With `Track::above` the menu goes up from its title, not down.

What a menu has above its rows, like the bar's calendar, is a
`menu::head::Head`, and the program's.

gpui needs the pictures: `assets::Assets`, or a source that looks there too.

## Tests

    cargo test -p efnyui

`HOSTED=1 FULL=1 sh crates/menubar/tests/nested/run.sh` has the bar and the
dock in a headless GNOME Shell, with a real pointer and keyboard.
