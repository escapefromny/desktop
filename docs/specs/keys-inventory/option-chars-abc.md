# Option characters: ABC Extended

Active when `option_chars = "abc"`. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Option characters, ABC Extended layout

Section: `optchars.abc` · Slot: `keymaps/15-option-chars.toml` · position 1

Context: `{ context = "gui", setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" } }`

Option and Shift-Option type the macOS layout's characters through IBus Unicode entry. Dead-key rows type the accent selected, so the next key can replace it (deadkeys files). Not active in terminals or remotes.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Option-0` | `unicode(U+00BA)` | type º (U+00BA, masculine ordinal indicator) |  |
| `Shift-Option-0` | `unicode(U+201A)` | type ‚ (U+201A, single low-9 quotation mark) |  |
| `Option-1` | `unicode(U+00A1)` | type ¡ (U+00A1, inverted exclamation mark) |  |
| `Shift-Option-1` | `unicode(U+2044)` | type ⁄ (U+2044, fraction slash) |  |
| `Option-2` | `unicode(U+2122)` | type ™ (U+2122, trade mark sign) |  |
| `Shift-Option-2` | `unicode(U+20AC)` | type € (U+20AC, euro sign) |  |
| `Option-3` | `unicode(U+00A3)` | type £ (U+00A3, pound sign) |  |
| `Shift-Option-3` | `unicode(U+2039)` | type ‹ (U+2039, single left-pointing angle quotation mark) |  |
| `Option-4` | `unicode(U+00A2)` | type ¢ (U+00A2, cent sign) |  |
| `Shift-Option-4` | `unicode(U+203A)` | type › (U+203A, single right-pointing angle quotation mark) |  |
| `Option-5` | `unicode(U+00A7)` | type § (U+00A7, section sign) |  |
| `Shift-Option-5` | `unicode(U+2020)` | type † (U+2020, dagger) |  |
| `Option-6` | `[unicode(U+02C6), Shift-Left, set(deadkey="U+02C6")]` | dead key: type U+02C6 (modifier letter circumflex accent), select it, arm it |  |
| `Shift-Option-6` | `unicode(U+0302)` | type ◌̂ (U+0302, combining circumflex accent) |  |
| `Option-7` | `unicode(U+00B6)` | type ¶ (U+00B6, pilcrow sign) |  |
| `Shift-Option-7` | `unicode(U+2021)` | type ‡ (U+2021, double dagger) |  |
| `Option-8` | `unicode(U+2022)` | type • (U+2022, bullet) |  |
| `Shift-Option-8` | `unicode(U+00B0)` | type ° (U+00B0, degree sign) |  |
| `Option-9` | `unicode(U+00AA)` | type ª (U+00AA, feminine ordinal indicator) |  |
| `Shift-Option-9` | `unicode(U+00B7)` | type · (U+00B7, middle dot) |  |
| `Option-A` | `[unicode(U+00AF), Shift-Left, set(deadkey="U+00AF")]` | dead key: type U+00AF (macron), select it, arm it |  |
| `Shift-Option-A` | `unicode(U+0304)` | type ◌̄ (U+0304, combining macron) |  |
| `Option-Apostrophe` | `unicode(U+00E6)` | type æ (U+00E6, latin small letter ae) |  |
| `Shift-Option-Apostrophe` | `unicode(U+00C6)` | type Æ (U+00C6, latin capital letter ae) |  |
| `Option-B` | `[unicode(U+02D8), Shift-Left, set(deadkey="U+02D8")]` | dead key: type U+02D8 (breve), select it, arm it |  |
| `Shift-Option-B` | `unicode(U+0306)` | type ◌̆ (U+0306, combining breve) |  |
| `Option-Backslash` | `unicode(U+00AB)` | type « (U+00AB, left-pointing double angle quotation mark) |  |
| `Shift-Option-Backslash` | `unicode(U+00BB)` | type » (U+00BB, right-pointing double angle quotation mark) |  |
| `Option-C` | `[unicode(U+00B8), Shift-Left, set(deadkey="U+00B8")]` | dead key: type U+00B8 (cedilla), select it, arm it |  |
| `Shift-Option-C` | `unicode(U+0327)` | type ◌̧ (U+0327, combining cedilla) |  |
| `Option-Comma` | `unicode(U+2264)` | type ≤ (U+2264, less-than or equal to) |  |
| `Shift-Option-Comma` | `unicode(U+201E)` | type „ (U+201E, double low-9 quotation mark) |  |
| `Option-D` | `unicode(U+00F0)` | type ð (U+00F0, latin small letter eth) |  |
| `Shift-Option-D` | `unicode(U+00D0)` | type Ð (U+00D0, latin capital letter eth) |  |
| `Option-Dot` | `unicode(U+2265)` | type ≥ (U+2265, greater-than or equal to) |  |
| `Shift-Option-Dot` | `[unicode(U+0294), Shift-Left, set(deadkey="U+0294")]` | dead key: type U+0294 (latin letter glottal stop), select it, arm it |  |
| `Option-E` | `[unicode(U+00B4), Shift-Left, set(deadkey="U+00B4")]` | dead key: type U+00B4 (acute accent), select it, arm it |  |
| `Shift-Option-E` | `unicode(U+0301)` | type ◌́ (U+0301, combining acute accent) |  |
| `Option-Equal` | `unicode(U+2260)` | type ≠ (U+2260, not equal to) |  |
| `Shift-Option-Equal` | `unicode(U+00B1)` | type ± (U+00B1, plus-minus sign) |  |
| `Option-F` | `unicode(U+0192)` | type ƒ (U+0192, latin small letter f with hook) |  |
| `Shift-Option-F` | `[unicode(U+02F7), Shift-Left, set(deadkey="U+02F7")]` | dead key: type U+02F7 (modifier letter low tilde), select it, arm it |  |
| `Option-G` | `unicode(U+00A9)` | type © (U+00A9, copyright sign) |  |
| `Shift-Option-G` | `[unicode(U+2038), Shift-Left, set(deadkey="U+2038")]` | dead key: type U+2038 (caret), select it, arm it |  |
| `Option-Grave` | `[unicode(U+0060), Shift-Left, set(deadkey="U+0060")]` | dead key: type U+0060 (grave accent), select it, arm it |  |
| `Shift-Option-Grave` | `unicode(U+0300)` | type ◌̀ (U+0300, combining grave accent) |  |
| `Option-H` | `[unicode(U+02CD), Shift-Left, set(deadkey="U+02CD")]` | dead key: type U+02CD (modifier letter low macron), select it, arm it |  |
| `Shift-Option-H` | `unicode(U+0331)` | type ◌̱ (U+0331, combining macron below) |  |
| `Option-I` | `[unicode(U+02BC), Shift-Left, set(deadkey="U+02BC")]` | dead key: type U+02BC (modifier letter apostrophe), select it, arm it |  |
| `Shift-Option-I` | `unicode(U+031B)` | type ◌̛ (U+031B, combining horn) |  |
| `Option-J` | `[unicode(U+02DD), Shift-Left, set(deadkey="U+02DD")]` | dead key: type U+02DD (double acute accent), select it, arm it |  |
| `Shift-Option-J` | `unicode(U+030B)` | type ◌̋ (U+030B, combining double acute accent) |  |
| `Option-K` | `[unicode(U+02DA), Shift-Left, set(deadkey="U+02DA")]` | dead key: type U+02DA (ring above), select it, arm it |  |
| `Shift-Option-K` | `unicode(U+030A)` | type ◌̊ (U+030A, combining ring above) |  |
| `Option-L` | `[unicode(U+002D), Shift-Left, set(deadkey="U+002D")]` | dead key: type U+002D (hyphen-minus), select it, arm it |  |
| `Shift-Option-L` | `unicode(U+0335)` | type ◌̵ (U+0335, combining short stroke overlay) |  |
| `Option-LeftBrace` | `unicode(U+201C)` | type “ (U+201C, left double quotation mark) |  |
| `Shift-Option-LeftBrace` | `unicode(U+201D)` | type ” (U+201D, right double quotation mark) |  |
| `Option-M` | `[unicode(U+02DB), Shift-Left, set(deadkey="U+02DB")]` | dead key: type U+02DB (ogonek), select it, arm it |  |
| `Shift-Option-M` | `unicode(U+0328)` | type ◌̨ (U+0328, combining ogonek) |  |
| `Option-Minus` | `unicode(U+2013)` | type – (U+2013, en dash) |  |
| `Shift-Option-Minus` | `unicode(U+2014)` | type — (U+2014, em dash) |  |
| `Option-N` | `[unicode(U+02DC), Shift-Left, set(deadkey="U+02DC")]` | dead key: type U+02DC (small tilde), select it, arm it |  |
| `Shift-Option-N` | `unicode(U+0303)` | type ◌̃ (U+0303, combining tilde) |  |
| `Option-O` | `unicode(U+00F8)` | type ø (U+00F8, latin small letter o with stroke) |  |
| `Shift-Option-O` | `unicode(U+00D8)` | type Ø (U+00D8, latin capital letter o with stroke) |  |
| `Option-P` | `[unicode(U+002C), Shift-Left, set(deadkey="U+002C")]` | dead key: type U+002C (comma), select it, arm it |  |
| `Shift-Option-P` | `unicode(U+0326)` | type ◌̦ (U+0326, combining comma below) |  |
| `Option-Q` | `unicode(U+0153)` | type œ (U+0153, latin small ligature oe) |  |
| `Shift-Option-Q` | `unicode(U+0152)` | type Œ (U+0152, latin capital ligature oe) |  |
| `Option-R` | `unicode(U+00AE)` | type ® (U+00AE, registered sign) |  |
| `Shift-Option-R` | `unicode(U+2030)` | type ‰ (U+2030, per mille sign) |  |
| `Option-RightBrace` | `unicode(U+2018)` | type ‘ (U+2018, left single quotation mark) |  |
| `Shift-Option-RightBrace` | `unicode(U+2019)` | type ’ (U+2019, right single quotation mark) |  |
| `Option-S` | `unicode(U+00DF)` | type ß (U+00DF, latin small letter sharp s) |  |
| `Shift-Option-S` | `[unicode(U+1D16), Shift-Left, set(deadkey="U+1D16")]` | dead key: type U+1D16 (latin small letter top half o), select it, arm it |  |
| `Option-Semicolon` | `unicode(U+2026)` | type … (U+2026, horizontal ellipsis) |  |
| `Shift-Option-Semicolon` | `[unicode(U+2116), Shift-Left, set(deadkey="U+2116")]` | dead key: type U+2116 (numero sign), select it, arm it |  |
| `Option-Slash` | `unicode(U+00F7)` | type ÷ (U+00F7, division sign) |  |
| `Shift-Option-Slash` | `unicode(U+00BF)` | type ¿ (U+00BF, inverted question mark) |  |
| `Option-T` | `unicode(U+00FE)` | type þ (U+00FE, latin small letter thorn) |  |
| `Shift-Option-T` | `unicode(U+00DE)` | type Þ (U+00DE, latin capital letter thorn) |  |
| `Option-U` | `[unicode(U+00A8), Shift-Left, set(deadkey="U+00A8")]` | dead key: type U+00A8 (diaeresis), select it, arm it |  |
| `Shift-Option-U` | `unicode(U+0308)` | type ◌̈ (U+0308, combining diaeresis) |  |
| `Option-V` | `[unicode(U+02C7), Shift-Left, set(deadkey="U+02C7")]` | dead key: type U+02C7 (caron), select it, arm it |  |
| `Shift-Option-V` | `unicode(U+030C)` | type ◌̌ (U+030C, combining caron) |  |
| `Option-W` | `[unicode(U+02D9), Shift-Left, set(deadkey="U+02D9")]` | dead key: type U+02D9 (dot above), select it, arm it |  |
| `Shift-Option-W` | `unicode(U+0307)` | type ◌̇ (U+0307, combining dot above) |  |
| `Option-X` | `[unicode(U+002E), Shift-Left, set(deadkey="U+002E")]` | dead key: type U+002E (full stop), select it, arm it |  |
| `Shift-Option-X` | `unicode(U+0323)` | type ◌̣ (U+0323, combining dot below) |  |
| `Option-Y` | `unicode(U+00A5)` | type ¥ (U+00A5, yen sign) |  |
| `Shift-Option-Y` | `[unicode(U+02F5), Shift-Left, set(deadkey="U+02F5")]` | dead key: type U+02F5 (modifier letter middle double grave accent), select it, arm it |  |
| `Option-Z` | `[unicode(U+02C0), Shift-Left, set(deadkey="U+02C0")]` | dead key: type U+02C0 (modifier letter glottal stop), select it, arm it |  |
| `Shift-Option-Z` | `unicode(U+0309)` | type ◌̉ (U+0309, combining hook above) |  |
