# efnyui

What EscapeFromNY's own programs share on the screen, so that it looks and
behaves the same in each. A gpui library; no program of its own.

| Module | What |
|---|---|
| `menu` | menus as on macOS: rows, flyouts, tracking by pointer and keyboard, the blink and fade, and the popup they are drawn in |
| `theme` | the colours everything is drawn in, which are the desktop's |
| `style`, `art`, `assets` | the sizes and pictures those are made of |
| `geometry` | points and rectangles |
| `thrift` | keeps a gpui program's memory small |

The menu bar (`crates/menubar`) and the dock (`crates/dock`) use it.

## Colours

No colour is written into what draws. A program calls `theme::follow` once as
it starts, and draws with `Theme::get`; when the desktop changes, every window
is drawn again. On Linux they
come from the desktop portal:

| Desktop | Colours |
|---|---|
| GNOME | libadwaita's, dark or light, with the accent and contrast that are set |
| KDE | its colour scheme's, with the accent; Breeze's until a scheme is chosen |
| any other with a portal | as GNOME's |
| macOS | AppKit's own, for the appearance and accent that are set. Not yet tried on a Mac |
| none of these | dark, as GNOME's |

The bar over a wallpaper goes by that instead (`crates/menubar/src/ui/look.rs`),
and the dock has see-through ones made of these (`crates/dock/src/stack/glass.rs`).

## Menus

Not on macOS yet: gpui has no popups there that belong to a window, so `view::open`
fails.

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
