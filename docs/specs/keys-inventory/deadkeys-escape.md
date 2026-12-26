# Dead keys: ending or replacing a pending accent

Read with [deadkeys.md](deadkeys.md). Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### ABC Extended layout: another accent while one is pending

Section: `deadkeys.abc.rearm` · Slot: `keymaps/10-deadkeys.toml` · position 31

Context: `{ state = { deadkey = ["U+002C", "U+002D", "U+002E", "U+0060", "U+00A8", "U+00AF", "U+00B4", "U+00B8", "U+0294", "U+02BC", "U+02C0", "U+02C6", "U+02C7", "U+02CD", "U+02D8", "U+02D9", "U+02DA", "U+02DB", "U+02DC", "U+02DD", "U+02F5", "U+02F7", "U+030F", "U+0311", "U+0330", "U+1D16", "U+2038", "U+2116"] }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+00B4" } }`

Any pending accent: type it, then start the new one.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-6` | `[unicode($deadkey), unicode(U+02C6), Shift-Left, set(deadkey="U+02C6")]` | type the pending accent, then arm U+02C6 (modifier letter circumflex accent) as the new dead key |  |
| `Option-A` | `[unicode($deadkey), unicode(U+00AF), Shift-Left, set(deadkey="U+00AF")]` | type the pending accent, then arm U+00AF (macron) as the new dead key |  |
| `Option-B` | `[unicode($deadkey), unicode(U+02D8), Shift-Left, set(deadkey="U+02D8")]` | type the pending accent, then arm U+02D8 (breve) as the new dead key |  |
| `Option-C` | `[unicode($deadkey), unicode(U+00B8), Shift-Left, set(deadkey="U+00B8")]` | type the pending accent, then arm U+00B8 (cedilla) as the new dead key |  |
| `Shift-Option-Dot` | `[unicode($deadkey), unicode(U+0294), Shift-Left, set(deadkey="U+0294")]` | type the pending accent, then arm U+0294 (latin letter glottal stop) as the new dead key |  |
| `Option-E` | `[unicode($deadkey), unicode(U+00B4), Shift-Left, set(deadkey="U+00B4")]` | type the pending accent, then arm U+00B4 (acute accent) as the new dead key |  |
| `Shift-Option-F` | `[unicode($deadkey), unicode(U+02F7), Shift-Left, set(deadkey="U+02F7")]` | type the pending accent, then arm U+02F7 (modifier letter low tilde) as the new dead key |  |
| `Shift-Option-G` | `[unicode($deadkey), unicode(U+2038), Shift-Left, set(deadkey="U+2038")]` | type the pending accent, then arm U+2038 (caret) as the new dead key |  |
| `Option-Grave` | `[unicode($deadkey), unicode(U+0060), Shift-Left, set(deadkey="U+0060")]` | type the pending accent, then arm U+0060 (grave accent) as the new dead key |  |
| `Option-H` | `[unicode($deadkey), unicode(U+02CD), Shift-Left, set(deadkey="U+02CD")]` | type the pending accent, then arm U+02CD (modifier letter low macron) as the new dead key |  |
| `Option-I` | `[unicode($deadkey), unicode(U+02BC), Shift-Left, set(deadkey="U+02BC")]` | type the pending accent, then arm U+02BC (modifier letter apostrophe) as the new dead key |  |
| `Option-J` | `[unicode($deadkey), unicode(U+02DD), Shift-Left, set(deadkey="U+02DD")]` | type the pending accent, then arm U+02DD (double acute accent) as the new dead key |  |
| `Option-K` | `[unicode($deadkey), unicode(U+02DA), Shift-Left, set(deadkey="U+02DA")]` | type the pending accent, then arm U+02DA (ring above) as the new dead key |  |
| `Option-L` | `[unicode($deadkey), unicode(U+002D), Shift-Left, set(deadkey="U+002D")]` | type the pending accent, then arm U+002D (hyphen-minus) as the new dead key |  |
| `Option-M` | `[unicode($deadkey), unicode(U+02DB), Shift-Left, set(deadkey="U+02DB")]` | type the pending accent, then arm U+02DB (ogonek) as the new dead key |  |
| `Option-N` | `[unicode($deadkey), unicode(U+02DC), Shift-Left, set(deadkey="U+02DC")]` | type the pending accent, then arm U+02DC (small tilde) as the new dead key |  |
| `Option-P` | `[unicode($deadkey), unicode(U+002C), Shift-Left, set(deadkey="U+002C")]` | type the pending accent, then arm U+002C (comma) as the new dead key |  |
| `Shift-Option-S` | `[unicode($deadkey), unicode(U+1D16), Shift-Left, set(deadkey="U+1D16")]` | type the pending accent, then arm U+1D16 (latin small letter top half o) as the new dead key |  |
| `Shift-Option-Semicolon` | `[unicode($deadkey), unicode(U+2116), Shift-Left, set(deadkey="U+2116")]` | type the pending accent, then arm U+2116 (numero sign) as the new dead key |  |
| `Option-U` | `[unicode($deadkey), unicode(U+00A8), Shift-Left, set(deadkey="U+00A8")]` | type the pending accent, then arm U+00A8 (diaeresis) as the new dead key |  |
| `Option-V` | `[unicode($deadkey), unicode(U+02C7), Shift-Left, set(deadkey="U+02C7")]` | type the pending accent, then arm U+02C7 (caron) as the new dead key |  |
| `Option-W` | `[unicode($deadkey), unicode(U+02D9), Shift-Left, set(deadkey="U+02D9")]` | type the pending accent, then arm U+02D9 (dot above) as the new dead key |  |
| `Option-X` | `[unicode($deadkey), unicode(U+002E), Shift-Left, set(deadkey="U+002E")]` | type the pending accent, then arm U+002E (full stop) as the new dead key |  |
| `Shift-Option-Y` | `[unicode($deadkey), unicode(U+02F5), Shift-Left, set(deadkey="U+02F5")]` | type the pending accent, then arm U+02F5 (modifier letter middle double grave accent) as the new dead key |  |
| `Option-Z` | `[unicode($deadkey), unicode(U+02C0), Shift-Left, set(deadkey="U+02C0")]` | type the pending accent, then arm U+02C0 (modifier letter glottal stop) as the new dead key |  |

### Any layout: keys that end a pending dead key

Section: `deadkeys.escape` · Slot: `keymaps/10-deadkeys.toml` · position 32

Context: `{ state = { deadkey = ["U+002C", "U+002D", "U+002E", "U+0060", "U+00A8", "U+00AF", "U+00B4", "U+00B8", "U+0294", "U+02BC", "U+02C0", "U+02C6", "U+02C7", "U+02CD", "U+02D8", "U+02D9", "U+02DA", "U+02DB", "U+02DC", "U+02DD", "U+02F5", "U+02F7", "U+030F", "U+0311", "U+0330", "U+1D16", "U+2038", "U+2116"] } }`

Test: `{ app = "org.gnome.Calculator", state = { deadkey = "U+00B4" } }`

These keys keep the accent as typed (the selection collapses because the accent is typed again over it) and then act normally. The last five Option rows re-arm a U.S. accent. Any key not listed here and not handled by an accent table clears the pending accent through `reset = "next_key"`, which replaces the source's catch-all clearing step.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `0` | `[unicode($deadkey), 0, set(deadkey="")]` | leave the accent in place, then do what 0 normally does |  |
| `Shift-0` | `[unicode($deadkey), Shift-0, set(deadkey="")]` | leave the accent in place, then do what Shift-0 normally does |  |
| `1` | `[unicode($deadkey), 1, set(deadkey="")]` | leave the accent in place, then do what 1 normally does |  |
| `Shift-1` | `[unicode($deadkey), Shift-1, set(deadkey="")]` | leave the accent in place, then do what Shift-1 normally does |  |
| `2` | `[unicode($deadkey), 2, set(deadkey="")]` | leave the accent in place, then do what 2 normally does |  |
| `Shift-2` | `[unicode($deadkey), Shift-2, set(deadkey="")]` | leave the accent in place, then do what Shift-2 normally does |  |
| `3` | `[unicode($deadkey), 3, set(deadkey="")]` | leave the accent in place, then do what 3 normally does |  |
| `Shift-3` | `[unicode($deadkey), Shift-3, set(deadkey="")]` | leave the accent in place, then do what Shift-3 normally does |  |
| `4` | `[unicode($deadkey), 4, set(deadkey="")]` | leave the accent in place, then do what 4 normally does |  |
| `Shift-4` | `[unicode($deadkey), Shift-4, set(deadkey="")]` | leave the accent in place, then do what Shift-4 normally does |  |
| `5` | `[unicode($deadkey), 5, set(deadkey="")]` | leave the accent in place, then do what 5 normally does |  |
| `Shift-5` | `[unicode($deadkey), Shift-5, set(deadkey="")]` | leave the accent in place, then do what Shift-5 normally does |  |
| `6` | `[unicode($deadkey), 6, set(deadkey="")]` | leave the accent in place, then do what 6 normally does |  |
| `Shift-6` | `[unicode($deadkey), Shift-6, set(deadkey="")]` | leave the accent in place, then do what Shift-6 normally does |  |
| `7` | `[unicode($deadkey), 7, set(deadkey="")]` | leave the accent in place, then do what 7 normally does |  |
| `Shift-7` | `[unicode($deadkey), Shift-7, set(deadkey="")]` | leave the accent in place, then do what Shift-7 normally does |  |
| `8` | `[unicode($deadkey), 8, set(deadkey="")]` | leave the accent in place, then do what 8 normally does |  |
| `Shift-8` | `[unicode($deadkey), Shift-8, set(deadkey="")]` | leave the accent in place, then do what Shift-8 normally does |  |
| `9` | `[unicode($deadkey), 9, set(deadkey="")]` | leave the accent in place, then do what 9 normally does |  |
| `Shift-9` | `[unicode($deadkey), Shift-9, set(deadkey="")]` | leave the accent in place, then do what Shift-9 normally does |  |
| `A` | `[unicode($deadkey), A, set(deadkey="")]` | leave the accent in place, then do what A normally does |  |
| `Shift-A` | `[unicode($deadkey), Shift-A, set(deadkey="")]` | leave the accent in place, then do what Shift-A normally does |  |
| `Cmd-A` | `[unicode($deadkey), Ctrl-A, set(deadkey="")]` | leave the accent in place, then do what Ctrl-A normally does |  |
| `Apostrophe` | `[unicode($deadkey), Apostrophe, set(deadkey="")]` | leave the accent in place, then do what Apostrophe normally does |  |
| `Shift-Apostrophe` | `[unicode($deadkey), Shift-Apostrophe, set(deadkey="")]` | leave the accent in place, then do what Shift-Apostrophe normally does |  |
| `B` | `[unicode($deadkey), B, set(deadkey="")]` | leave the accent in place, then do what B normally does |  |
| `Shift-B` | `[unicode($deadkey), Shift-B, set(deadkey="")]` | leave the accent in place, then do what Shift-B normally does |  |
| `Backslash` | `[unicode($deadkey), Backslash, set(deadkey="")]` | leave the accent in place, then do what Backslash normally does |  |
| `Shift-Backslash` | `[unicode($deadkey), Shift-Backslash, set(deadkey="")]` | leave the accent in place, then do what Shift-Backslash normally does |  |
| `Backspace` | `[unicode($deadkey), Backspace, set(deadkey="")]` | leave the accent in place, then do what Backspace normally does |  |
| `C` | `[unicode($deadkey), C, set(deadkey="")]` | leave the accent in place, then do what C normally does |  |
| `Shift-C` | `[unicode($deadkey), Shift-C, set(deadkey="")]` | leave the accent in place, then do what Shift-C normally does |  |
| `Cmd-C` | `[unicode($deadkey), Ctrl-C, set(deadkey="")]` | leave the accent in place, then do what Ctrl-C normally does |  |
| `Comma` | `[unicode($deadkey), Comma, set(deadkey="")]` | leave the accent in place, then do what Comma normally does |  |
| `Shift-Comma` | `[unicode($deadkey), Shift-Comma, set(deadkey="")]` | leave the accent in place, then do what Shift-Comma normally does |  |
| `D` | `[unicode($deadkey), D, set(deadkey="")]` | leave the accent in place, then do what D normally does |  |
| `Shift-D` | `[unicode($deadkey), Shift-D, set(deadkey="")]` | leave the accent in place, then do what Shift-D normally does |  |
| `Delete` | `[unicode($deadkey), set(deadkey="")]` | leave the accent in place and consume the key |  |
| `Dot` | `[unicode($deadkey), Dot, set(deadkey="")]` | leave the accent in place, then do what Dot normally does |  |
| `Shift-Dot` | `[unicode($deadkey), Shift-Dot, set(deadkey="")]` | leave the accent in place, then do what Shift-Dot normally does |  |
| `Down` | `[unicode($deadkey), Down, set(deadkey="")]` | leave the accent in place, then do what Down normally does |  |
| `E` | `[unicode($deadkey), E, set(deadkey="")]` | leave the accent in place, then do what E normally does |  |
| `Shift-E` | `[unicode($deadkey), Shift-E, set(deadkey="")]` | leave the accent in place, then do what Shift-E normally does |  |
| `Option-E` | `[unicode($deadkey), unicode(U+00B4), Shift-Left, set(deadkey="U+00B4")]` | type the pending accent, then arm U+00B4 (acute accent) as the new dead key |  |
| `Enter` | `[unicode($deadkey), Enter, set(deadkey="")]` | leave the accent in place, then do what Enter normally does |  |
| `Equal` | `[unicode($deadkey), Equal, set(deadkey="")]` | leave the accent in place, then do what Equal normally does |  |
| `Shift-Equal` | `[unicode($deadkey), Shift-Equal, set(deadkey="")]` | leave the accent in place, then do what Shift-Equal normally does |  |
| `Esc` | `[unicode($deadkey), set(deadkey="")]` | leave the accent in place and consume the key |  |
| `F` | `[unicode($deadkey), F, set(deadkey="")]` | leave the accent in place, then do what F normally does |  |
| `Shift-F` | `[unicode($deadkey), Shift-F, set(deadkey="")]` | leave the accent in place, then do what Shift-F normally does |  |
| `G` | `[unicode($deadkey), G, set(deadkey="")]` | leave the accent in place, then do what G normally does |  |
| `Shift-G` | `[unicode($deadkey), Shift-G, set(deadkey="")]` | leave the accent in place, then do what Shift-G normally does |  |
| `Grave` | `[unicode($deadkey), Grave, set(deadkey="")]` | leave the accent in place, then do what Grave normally does |  |
| `Shift-Grave` | `[unicode($deadkey), Shift-Grave, set(deadkey="")]` | leave the accent in place, then do what Shift-Grave normally does |  |
| `Option-Grave` | `[unicode($deadkey), unicode(U+0060), Shift-Left, set(deadkey="U+0060")]` | type the pending accent, then arm U+0060 (grave accent) as the new dead key |  |
| `Cmd-Grave` | `[unicode($deadkey), bind(Alt-Grave), set(deadkey="")]` | leave the accent in place, then do what bind(Alt-Grave) normally does |  |
| `Shift-Cmd-Grave` | `[unicode($deadkey), bind(Alt-Shift-Grave), set(deadkey="")]` | leave the accent in place, then do what bind(Alt-Shift-Grave) normally does |  |
| `H` | `[unicode($deadkey), H, set(deadkey="")]` | leave the accent in place, then do what H normally does |  |
| `Shift-H` | `[unicode($deadkey), Shift-H, set(deadkey="")]` | leave the accent in place, then do what Shift-H normally does |  |
| `I` | `[unicode($deadkey), I, set(deadkey="")]` | leave the accent in place, then do what I normally does |  |
| `Shift-I` | `[unicode($deadkey), Shift-I, set(deadkey="")]` | leave the accent in place, then do what Shift-I normally does |  |
| `Option-I` | `[unicode($deadkey), unicode(U+02C6), Shift-Left, set(deadkey="U+02C6")]` | type the pending accent, then arm U+02C6 (modifier letter circumflex accent) as the new dead key |  |
| `J` | `[unicode($deadkey), J, set(deadkey="")]` | leave the accent in place, then do what J normally does |  |
| `Shift-J` | `[unicode($deadkey), Shift-J, set(deadkey="")]` | leave the accent in place, then do what Shift-J normally does |  |
| `K` | `[unicode($deadkey), K, set(deadkey="")]` | leave the accent in place, then do what K normally does |  |
| `Shift-K` | `[unicode($deadkey), Shift-K, set(deadkey="")]` | leave the accent in place, then do what Shift-K normally does |  |
| `L` | `[unicode($deadkey), L, set(deadkey="")]` | leave the accent in place, then do what L normally does |  |
| `Shift-L` | `[unicode($deadkey), Shift-L, set(deadkey="")]` | leave the accent in place, then do what Shift-L normally does |  |
| `Left` | `[unicode($deadkey), Left, set(deadkey="")]` | leave the accent in place, then do what Left normally does |  |
| `LeftBrace` | `[unicode($deadkey), LeftBrace, set(deadkey="")]` | leave the accent in place, then do what LeftBrace normally does |  |
| `Shift-LeftBrace` | `[unicode($deadkey), Shift-LeftBrace, set(deadkey="")]` | leave the accent in place, then do what Shift-LeftBrace normally does |  |
| `M` | `[unicode($deadkey), M, set(deadkey="")]` | leave the accent in place, then do what M normally does |  |
| `Shift-M` | `[unicode($deadkey), Shift-M, set(deadkey="")]` | leave the accent in place, then do what Shift-M normally does |  |
| `Minus` | `[unicode($deadkey), Minus, set(deadkey="")]` | leave the accent in place, then do what Minus normally does |  |
| `Shift-Minus` | `[unicode($deadkey), Shift-Minus, set(deadkey="")]` | leave the accent in place, then do what Shift-Minus normally does |  |
| `N` | `[unicode($deadkey), N, set(deadkey="")]` | leave the accent in place, then do what N normally does |  |
| `Shift-N` | `[unicode($deadkey), Shift-N, set(deadkey="")]` | leave the accent in place, then do what Shift-N normally does |  |
| `Option-N` | `[unicode($deadkey), unicode(U+02DC), Shift-Left, set(deadkey="U+02DC")]` | type the pending accent, then arm U+02DC (small tilde) as the new dead key |  |
| `O` | `[unicode($deadkey), O, set(deadkey="")]` | leave the accent in place, then do what O normally does |  |
| `Shift-O` | `[unicode($deadkey), Shift-O, set(deadkey="")]` | leave the accent in place, then do what Shift-O normally does |  |
| `P` | `[unicode($deadkey), P, set(deadkey="")]` | leave the accent in place, then do what P normally does |  |
| `Shift-P` | `[unicode($deadkey), Shift-P, set(deadkey="")]` | leave the accent in place, then do what Shift-P normally does |  |
| `Q` | `[unicode($deadkey), Q, set(deadkey="")]` | leave the accent in place, then do what Q normally does |  |
| `Shift-Q` | `[unicode($deadkey), Shift-Q, set(deadkey="")]` | leave the accent in place, then do what Shift-Q normally does |  |
| `R` | `[unicode($deadkey), R, set(deadkey="")]` | leave the accent in place, then do what R normally does |  |
| `Shift-R` | `[unicode($deadkey), Shift-R, set(deadkey="")]` | leave the accent in place, then do what Shift-R normally does |  |
| `Right` | `[unicode($deadkey), Right, set(deadkey="")]` | leave the accent in place, then do what Right normally does |  |
| `RightBrace` | `[unicode($deadkey), RightBrace, set(deadkey="")]` | leave the accent in place, then do what RightBrace normally does |  |
| `Shift-RightBrace` | `[unicode($deadkey), Shift-RightBrace, set(deadkey="")]` | leave the accent in place, then do what Shift-RightBrace normally does |  |
| `S` | `[unicode($deadkey), S, set(deadkey="")]` | leave the accent in place, then do what S normally does |  |
| `Shift-S` | `[unicode($deadkey), Shift-S, set(deadkey="")]` | leave the accent in place, then do what Shift-S normally does |  |
| `Semicolon` | `[unicode($deadkey), Semicolon, set(deadkey="")]` | leave the accent in place, then do what Semicolon normally does |  |
| `Shift-Semicolon` | `[unicode($deadkey), Shift-Semicolon, set(deadkey="")]` | leave the accent in place, then do what Shift-Semicolon normally does |  |
| `Slash` | `[unicode($deadkey), Slash, set(deadkey="")]` | leave the accent in place, then do what Slash normally does |  |
| `Shift-Slash` | `[unicode($deadkey), Shift-Slash, set(deadkey="")]` | leave the accent in place, then do what Shift-Slash normally does |  |
| `Space` | `[unicode($deadkey), set(deadkey="")]` | leave the accent in place and consume the key |  |
| `T` | `[unicode($deadkey), T, set(deadkey="")]` | leave the accent in place, then do what T normally does |  |
| `Shift-T` | `[unicode($deadkey), Shift-T, set(deadkey="")]` | leave the accent in place, then do what Shift-T normally does |  |
| `Tab` | `[unicode($deadkey), Tab, set(deadkey="")]` | leave the accent in place, then do what Tab normally does |  |
| `Cmd-Tab` | `[unicode($deadkey), bind(Alt-Tab), set(deadkey="")]` | leave the accent in place, then do what bind(Alt-Tab) normally does |  |
| `Shift-Cmd-Tab` | `[unicode($deadkey), bind(Alt-Shift-Tab), set(deadkey="")]` | leave the accent in place, then do what bind(Alt-Shift-Tab) normally does |  |
| `U` | `[unicode($deadkey), U, set(deadkey="")]` | leave the accent in place, then do what U normally does |  |
| `Shift-U` | `[unicode($deadkey), Shift-U, set(deadkey="")]` | leave the accent in place, then do what Shift-U normally does |  |
| `Option-U` | `[unicode($deadkey), unicode(U+00A8), Shift-Left, set(deadkey="U+00A8")]` | type the pending accent, then arm U+00A8 (diaeresis) as the new dead key |  |
| `Up` | `[unicode($deadkey), Up, set(deadkey="")]` | leave the accent in place, then do what Up normally does |  |
| `V` | `[unicode($deadkey), V, set(deadkey="")]` | leave the accent in place, then do what V normally does |  |
| `Shift-V` | `[unicode($deadkey), Shift-V, set(deadkey="")]` | leave the accent in place, then do what Shift-V normally does |  |
| `Cmd-V` | `[unicode($deadkey), Ctrl-V, set(deadkey="")]` | leave the accent in place, then do what Ctrl-V normally does |  |
| `W` | `[unicode($deadkey), W, set(deadkey="")]` | leave the accent in place, then do what W normally does |  |
| `Shift-W` | `[unicode($deadkey), Shift-W, set(deadkey="")]` | leave the accent in place, then do what Shift-W normally does |  |
| `X` | `[unicode($deadkey), X, set(deadkey="")]` | leave the accent in place, then do what X normally does |  |
| `Shift-X` | `[unicode($deadkey), Shift-X, set(deadkey="")]` | leave the accent in place, then do what Shift-X normally does |  |
| `Cmd-X` | `[unicode($deadkey), Ctrl-X, set(deadkey="")]` | leave the accent in place, then do what Ctrl-X normally does |  |
| `Y` | `[unicode($deadkey), Y, set(deadkey="")]` | leave the accent in place, then do what Y normally does |  |
| `Shift-Y` | `[unicode($deadkey), Shift-Y, set(deadkey="")]` | leave the accent in place, then do what Shift-Y normally does |  |
| `Z` | `[unicode($deadkey), Z, set(deadkey="")]` | leave the accent in place, then do what Z normally does |  |
| `Shift-Z` | `[unicode($deadkey), Shift-Z, set(deadkey="")]` | leave the accent in place, then do what Shift-Z normally does |  |
| `Cmd-Z` | `[unicode($deadkey), Ctrl-Z, set(deadkey="")]` | leave the accent in place, then do what Ctrl-Z normally does |  |
