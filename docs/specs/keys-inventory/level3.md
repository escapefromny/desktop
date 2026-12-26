# Level 3 through Left Option

For layouts that put a level-3 shift on Right Alt. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Left Option reaches the AltGr layers

Section: `level3.left-option` · Slot: `keymaps/20-user-hardware.toml` · position 1

Context: `{ context = "gui", feature = "level3_left_alt" }`

Test: `{ app = "org.gnome.Calculator" }`

Left Option plus a character key goes out as AltGr (Right Alt) plus that key, and Shift-Left-Option as Shift-AltGr, so layouts with a level-3 shift on Right Alt give their third and fourth level characters from the left key too. Bare Left Option and Option-click are untouched, and combos that also hold Cmd or Ctrl do not match. Right Option is never rewritten. Not active in terminals or remotes. These rows match only the left key: `LOption` is not in keys.md's role list (gaps.md G1).

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `LOption-0` | `AltGr-0` | the key's AltGr layer |  |
| `Shift-LOption-0` | `Shift-AltGr-0` | the key's AltGr layer |  |
| `LOption-1` | `AltGr-1` | the key's AltGr layer |  |
| `Shift-LOption-1` | `Shift-AltGr-1` | the key's AltGr layer |  |
| `LOption-2` | `AltGr-2` | the key's AltGr layer |  |
| `Shift-LOption-2` | `Shift-AltGr-2` | the key's AltGr layer |  |
| `LOption-3` | `AltGr-3` | the key's AltGr layer |  |
| `Shift-LOption-3` | `Shift-AltGr-3` | the key's AltGr layer |  |
| `LOption-4` | `AltGr-4` | the key's AltGr layer |  |
| `Shift-LOption-4` | `Shift-AltGr-4` | the key's AltGr layer |  |
| `LOption-5` | `AltGr-5` | the key's AltGr layer |  |
| `Shift-LOption-5` | `Shift-AltGr-5` | the key's AltGr layer |  |
| `LOption-6` | `AltGr-6` | the key's AltGr layer |  |
| `Shift-LOption-6` | `Shift-AltGr-6` | the key's AltGr layer |  |
| `LOption-7` | `AltGr-7` | the key's AltGr layer |  |
| `Shift-LOption-7` | `Shift-AltGr-7` | the key's AltGr layer |  |
| `LOption-8` | `AltGr-8` | the key's AltGr layer |  |
| `Shift-LOption-8` | `Shift-AltGr-8` | the key's AltGr layer |  |
| `LOption-9` | `AltGr-9` | the key's AltGr layer |  |
| `Shift-LOption-9` | `Shift-AltGr-9` | the key's AltGr layer |  |
| `LOption-A` | `AltGr-A` | the key's AltGr layer |  |
| `Shift-LOption-A` | `Shift-AltGr-A` | the key's AltGr layer |  |
| `LOption-Apostrophe` | `AltGr-Apostrophe` | the key's AltGr layer |  |
| `Shift-LOption-Apostrophe` | `Shift-AltGr-Apostrophe` | the key's AltGr layer |  |
| `LOption-B` | `AltGr-B` | the key's AltGr layer |  |
| `Shift-LOption-B` | `Shift-AltGr-B` | the key's AltGr layer |  |
| `LOption-Backslash` | `AltGr-Backslash` | the key's AltGr layer |  |
| `Shift-LOption-Backslash` | `Shift-AltGr-Backslash` | the key's AltGr layer |  |
| `LOption-C` | `AltGr-C` | the key's AltGr layer |  |
| `Shift-LOption-C` | `Shift-AltGr-C` | the key's AltGr layer |  |
| `LOption-Comma` | `AltGr-Comma` | the key's AltGr layer |  |
| `Shift-LOption-Comma` | `Shift-AltGr-Comma` | the key's AltGr layer |  |
| `LOption-D` | `AltGr-D` | the key's AltGr layer |  |
| `Shift-LOption-D` | `Shift-AltGr-D` | the key's AltGr layer |  |
| `LOption-Dot` | `AltGr-Dot` | the key's AltGr layer |  |
| `Shift-LOption-Dot` | `Shift-AltGr-Dot` | the key's AltGr layer |  |
| `LOption-E` | `AltGr-E` | the key's AltGr layer |  |
| `Shift-LOption-E` | `Shift-AltGr-E` | the key's AltGr layer |  |
| `LOption-Equal` | `AltGr-Equal` | the key's AltGr layer |  |
| `Shift-LOption-Equal` | `Shift-AltGr-Equal` | the key's AltGr layer |  |
| `LOption-F` | `AltGr-F` | the key's AltGr layer |  |
| `Shift-LOption-F` | `Shift-AltGr-F` | the key's AltGr layer |  |
| `LOption-G` | `AltGr-G` | the key's AltGr layer |  |
| `Shift-LOption-G` | `Shift-AltGr-G` | the key's AltGr layer |  |
| `LOption-Grave` | `AltGr-Grave` | the key's AltGr layer |  |
| `Shift-LOption-Grave` | `Shift-AltGr-Grave` | the key's AltGr layer |  |
| `LOption-H` | `AltGr-H` | the key's AltGr layer |  |
| `Shift-LOption-H` | `Shift-AltGr-H` | the key's AltGr layer |  |
| `LOption-I` | `AltGr-I` | the key's AltGr layer |  |
| `Shift-LOption-I` | `Shift-AltGr-I` | the key's AltGr layer |  |
| `LOption-J` | `AltGr-J` | the key's AltGr layer |  |
| `Shift-LOption-J` | `Shift-AltGr-J` | the key's AltGr layer |  |
| `LOption-K` | `AltGr-K` | the key's AltGr layer |  |
| `Shift-LOption-K` | `Shift-AltGr-K` | the key's AltGr layer |  |
| `LOption-L` | `AltGr-L` | the key's AltGr layer |  |
| `Shift-LOption-L` | `Shift-AltGr-L` | the key's AltGr layer |  |
| `LOption-LeftBrace` | `AltGr-LeftBrace` | the key's AltGr layer |  |
| `Shift-LOption-LeftBrace` | `Shift-AltGr-LeftBrace` | the key's AltGr layer |  |
| `LOption-M` | `AltGr-M` | the key's AltGr layer |  |
| `Shift-LOption-M` | `Shift-AltGr-M` | the key's AltGr layer |  |
| `LOption-Minus` | `AltGr-Minus` | the key's AltGr layer |  |
| `Shift-LOption-Minus` | `Shift-AltGr-Minus` | the key's AltGr layer |  |
| `LOption-N` | `AltGr-N` | the key's AltGr layer |  |
| `Shift-LOption-N` | `Shift-AltGr-N` | the key's AltGr layer |  |
| `LOption-O` | `AltGr-O` | the key's AltGr layer |  |
| `Shift-LOption-O` | `Shift-AltGr-O` | the key's AltGr layer |  |
| `LOption-P` | `AltGr-P` | the key's AltGr layer |  |
| `Shift-LOption-P` | `Shift-AltGr-P` | the key's AltGr layer |  |
| `LOption-Q` | `AltGr-Q` | the key's AltGr layer |  |
| `Shift-LOption-Q` | `Shift-AltGr-Q` | the key's AltGr layer |  |
| `LOption-R` | `AltGr-R` | the key's AltGr layer |  |
| `Shift-LOption-R` | `Shift-AltGr-R` | the key's AltGr layer |  |
| `LOption-RightBrace` | `AltGr-RightBrace` | the key's AltGr layer |  |
| `Shift-LOption-RightBrace` | `Shift-AltGr-RightBrace` | the key's AltGr layer |  |
| `LOption-S` | `AltGr-S` | the key's AltGr layer |  |
| `Shift-LOption-S` | `Shift-AltGr-S` | the key's AltGr layer |  |
| `LOption-Semicolon` | `AltGr-Semicolon` | the key's AltGr layer |  |
| `Shift-LOption-Semicolon` | `Shift-AltGr-Semicolon` | the key's AltGr layer |  |
| `LOption-Slash` | `AltGr-Slash` | the key's AltGr layer |  |
| `Shift-LOption-Slash` | `Shift-AltGr-Slash` | the key's AltGr layer |  |
| `LOption-T` | `AltGr-T` | the key's AltGr layer |  |
| `Shift-LOption-T` | `Shift-AltGr-T` | the key's AltGr layer |  |
| `LOption-U` | `AltGr-U` | the key's AltGr layer |  |
| `Shift-LOption-U` | `Shift-AltGr-U` | the key's AltGr layer |  |
| `LOption-V` | `AltGr-V` | the key's AltGr layer |  |
| `Shift-LOption-V` | `Shift-AltGr-V` | the key's AltGr layer |  |
| `LOption-W` | `AltGr-W` | the key's AltGr layer |  |
| `Shift-LOption-W` | `Shift-AltGr-W` | the key's AltGr layer |  |
| `LOption-X` | `AltGr-X` | the key's AltGr layer |  |
| `Shift-LOption-X` | `Shift-AltGr-X` | the key's AltGr layer |  |
| `LOption-Y` | `AltGr-Y` | the key's AltGr layer |  |
| `Shift-LOption-Y` | `Shift-AltGr-Y` | the key's AltGr layer |  |
| `LOption-Z` | `AltGr-Z` | the key's AltGr layer |  |
| `Shift-LOption-Z` | `Shift-AltGr-Z` | the key's AltGr layer |  |
