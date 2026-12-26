# Dead keys: ABC Extended layout, part 1

What the next key types while an ABC Extended accent is pending. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### ABC Extended layout: after the grave accent dead key

Section: `deadkeys.abc.u0060` · Slot: `keymaps/10-deadkeys.toml` · position 1

Context: `{ state = { deadkey = "U+0060" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+0060" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+00E0)` | type à (U+00E0, latin small letter a with grave) |  |
| `Shift-A` | `unicode(U+00C0)` | type À (U+00C0, latin capital letter a with grave) |  |
| `E` | `unicode(U+00E8)` | type è (U+00E8, latin small letter e with grave) |  |
| `Shift-E` | `unicode(U+00C8)` | type È (U+00C8, latin capital letter e with grave) |  |
| `I` | `unicode(U+00EC)` | type ì (U+00EC, latin small letter i with grave) |  |
| `Shift-I` | `unicode(U+00CC)` | type Ì (U+00CC, latin capital letter i with grave) |  |
| `N` | `unicode(U+01F9)` | type ǹ (U+01F9, latin small letter n with grave) |  |
| `Shift-N` | `unicode(U+01F8)` | type Ǹ (U+01F8, latin capital letter n with grave) |  |
| `O` | `unicode(U+00F2)` | type ò (U+00F2, latin small letter o with grave) |  |
| `Shift-O` | `unicode(U+00D2)` | type Ò (U+00D2, latin capital letter o with grave) |  |
| `U` | `unicode(U+00F9)` | type ù (U+00F9, latin small letter u with grave) |  |
| `Shift-U` | `unicode(U+00D9)` | type Ù (U+00D9, latin capital letter u with grave) |  |
| `V` | `unicode(U+01DC)` | type ǜ (U+01DC, latin small letter u with diaeresis and grave) |  |
| `Shift-V` | `unicode(U+01DB)` | type Ǜ (U+01DB, latin capital letter u with diaeresis and grave) |  |
| `W` | `unicode(U+1E81)` | type ẁ (U+1E81, latin small letter w with grave) |  |
| `Shift-W` | `unicode(U+1E80)` | type Ẁ (U+1E80, latin capital letter w with grave) |  |
| `Y` | `unicode(U+1EF3)` | type ỳ (U+1EF3, latin small letter y with grave) |  |
| `Shift-Y` | `unicode(U+1EF2)` | type Ỳ (U+1EF2, latin capital letter y with grave) |  |

### ABC Extended layout: after the modifier letter circumflex accent dead key

Section: `deadkeys.abc.u02c6` · Slot: `keymaps/10-deadkeys.toml` · position 2

Context: `{ state = { deadkey = "U+02C6" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+02C6" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+00E2)` | type â (U+00E2, latin small letter a with circumflex) |  |
| `Shift-A` | `unicode(U+00C2)` | type Â (U+00C2, latin capital letter a with circumflex) |  |
| `C` | `unicode(U+0109)` | type ĉ (U+0109, latin small letter c with circumflex) |  |
| `Shift-C` | `unicode(U+0108)` | type Ĉ (U+0108, latin capital letter c with circumflex) |  |
| `E` | `unicode(U+00EA)` | type ê (U+00EA, latin small letter e with circumflex) |  |
| `Shift-E` | `unicode(U+00CA)` | type Ê (U+00CA, latin capital letter e with circumflex) |  |
| `G` | `unicode(U+011D)` | type ĝ (U+011D, latin small letter g with circumflex) |  |
| `Shift-G` | `unicode(U+011C)` | type Ĝ (U+011C, latin capital letter g with circumflex) |  |
| `H` | `unicode(U+0125)` | type ĥ (U+0125, latin small letter h with circumflex) |  |
| `Shift-H` | `unicode(U+0124)` | type Ĥ (U+0124, latin capital letter h with circumflex) |  |
| `I` | `unicode(U+00EE)` | type î (U+00EE, latin small letter i with circumflex) |  |
| `Shift-I` | `unicode(U+00CE)` | type Î (U+00CE, latin capital letter i with circumflex) |  |
| `J` | `unicode(U+0135)` | type ĵ (U+0135, latin small letter j with circumflex) |  |
| `Shift-J` | `unicode(U+0134)` | type Ĵ (U+0134, latin capital letter j with circumflex) |  |
| `M` | `[unicode(U+006D), unicode(U+0302)]` | type m (U+006D) followed by U+0302 (combining circumflex accent) |  |
| `Shift-M` | `[unicode(U+004D), unicode(U+0302)]` | type M (U+004D) followed by U+0302 (combining circumflex accent) |  |
| `N` | `[unicode(U+006E), unicode(U+0302)]` | type n (U+006E) followed by U+0302 (combining circumflex accent) |  |
| `Shift-N` | `[unicode(U+004E), unicode(U+0302)]` | type N (U+004E) followed by U+0302 (combining circumflex accent) |  |
| `O` | `unicode(U+00F4)` | type ô (U+00F4, latin small letter o with circumflex) |  |
| `Shift-O` | `unicode(U+00D4)` | type Ô (U+00D4, latin capital letter o with circumflex) |  |
| `S` | `unicode(U+015D)` | type ŝ (U+015D, latin small letter s with circumflex) |  |
| `Shift-S` | `unicode(U+015C)` | type Ŝ (U+015C, latin capital letter s with circumflex) |  |
| `U` | `unicode(U+00FB)` | type û (U+00FB, latin small letter u with circumflex) |  |
| `Shift-U` | `unicode(U+00DB)` | type Û (U+00DB, latin capital letter u with circumflex) |  |
| `W` | `unicode(U+0175)` | type ŵ (U+0175, latin small letter w with circumflex) |  |
| `Shift-W` | `unicode(U+0174)` | type Ŵ (U+0174, latin capital letter w with circumflex) |  |
| `Y` | `unicode(U+0177)` | type ŷ (U+0177, latin small letter y with circumflex) |  |
| `Shift-Y` | `unicode(U+0176)` | type Ŷ (U+0176, latin capital letter y with circumflex) |  |
| `Z` | `unicode(U+1E91)` | type ẑ (U+1E91, latin small letter z with circumflex) |  |
| `Shift-Z` | `unicode(U+1E90)` | type Ẑ (U+1E90, latin capital letter z with circumflex) |  |

### ABC Extended layout: after the dot above dead key

Section: `deadkeys.abc.u02d9` · Slot: `keymaps/10-deadkeys.toml` · position 3

Context: `{ state = { deadkey = "U+02D9" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+02D9" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+0227)` | type ȧ (U+0227, latin small letter a with dot above) |  |
| `Shift-A` | `unicode(U+0226)` | type Ȧ (U+0226, latin capital letter a with dot above) |  |
| `B` | `unicode(U+1E03)` | type ḃ (U+1E03, latin small letter b with dot above) |  |
| `Shift-B` | `unicode(U+1E02)` | type Ḃ (U+1E02, latin capital letter b with dot above) |  |
| `C` | `unicode(U+010B)` | type ċ (U+010B, latin small letter c with dot above) |  |
| `Shift-C` | `unicode(U+010A)` | type Ċ (U+010A, latin capital letter c with dot above) |  |
| `D` | `unicode(U+1E0B)` | type ḋ (U+1E0B, latin small letter d with dot above) |  |
| `Shift-D` | `unicode(U+1E0A)` | type Ḋ (U+1E0A, latin capital letter d with dot above) |  |
| `E` | `unicode(U+0117)` | type ė (U+0117, latin small letter e with dot above) |  |
| `Shift-E` | `unicode(U+0116)` | type Ė (U+0116, latin capital letter e with dot above) |  |
| `F` | `unicode(U+1E1F)` | type ḟ (U+1E1F, latin small letter f with dot above) |  |
| `Shift-F` | `unicode(U+1E1E)` | type Ḟ (U+1E1E, latin capital letter f with dot above) |  |
| `G` | `unicode(U+0121)` | type ġ (U+0121, latin small letter g with dot above) |  |
| `Shift-G` | `unicode(U+0120)` | type Ġ (U+0120, latin capital letter g with dot above) |  |
| `H` | `unicode(U+1E23)` | type ḣ (U+1E23, latin small letter h with dot above) |  |
| `Shift-H` | `unicode(U+1E22)` | type Ḣ (U+1E22, latin capital letter h with dot above) |  |
| `I` | `unicode(U+0131)` | type ı (U+0131, latin small letter dotless i) |  |
| `Shift-I` | `unicode(U+0130)` | type İ (U+0130, latin capital letter i with dot above) |  |
| `M` | `unicode(U+1E41)` | type ṁ (U+1E41, latin small letter m with dot above) |  |
| `Shift-M` | `unicode(U+1E40)` | type Ṁ (U+1E40, latin capital letter m with dot above) |  |
| `N` | `unicode(U+1E45)` | type ṅ (U+1E45, latin small letter n with dot above) |  |
| `Shift-N` | `unicode(U+1E44)` | type Ṅ (U+1E44, latin capital letter n with dot above) |  |
| `O` | `unicode(U+022F)` | type ȯ (U+022F, latin small letter o with dot above) |  |
| `Shift-O` | `unicode(U+022E)` | type Ȯ (U+022E, latin capital letter o with dot above) |  |
| `P` | `unicode(U+1E57)` | type ṗ (U+1E57, latin small letter p with dot above) |  |
| `Shift-P` | `unicode(U+1E56)` | type Ṗ (U+1E56, latin capital letter p with dot above) |  |
| `R` | `unicode(U+1E59)` | type ṙ (U+1E59, latin small letter r with dot above) |  |
| `Shift-R` | `unicode(U+1E58)` | type Ṙ (U+1E58, latin capital letter r with dot above) |  |
| `S` | `unicode(U+1E61)` | type ṡ (U+1E61, latin small letter s with dot above) |  |
| `Shift-S` | `unicode(U+1E60)` | type Ṡ (U+1E60, latin capital letter s with dot above) |  |
| `T` | `unicode(U+1E6B)` | type ṫ (U+1E6B, latin small letter t with dot above) |  |
| `Shift-T` | `unicode(U+1E6A)` | type Ṫ (U+1E6A, latin capital letter t with dot above) |  |
| `W` | `unicode(U+1E87)` | type ẇ (U+1E87, latin small letter w with dot above) |  |
| `Shift-W` | `unicode(U+1E86)` | type Ẇ (U+1E86, latin capital letter w with dot above) |  |
| `X` | `unicode(U+1E8B)` | type ẋ (U+1E8B, latin small letter x with dot above) |  |
| `Shift-X` | `unicode(U+1E8A)` | type Ẋ (U+1E8A, latin capital letter x with dot above) |  |
| `Y` | `unicode(U+1E8F)` | type ẏ (U+1E8F, latin small letter y with dot above) |  |
| `Shift-Y` | `unicode(U+1E8E)` | type Ẏ (U+1E8E, latin capital letter y with dot above) |  |
| `Z` | `unicode(U+017C)` | type ż (U+017C, latin small letter z with dot above) |  |
| `Shift-Z` | `unicode(U+017B)` | type Ż (U+017B, latin capital letter z with dot above) |  |

### ABC Extended layout: after the acute accent dead key

Section: `deadkeys.abc.u00b4` · Slot: `keymaps/10-deadkeys.toml` · position 4

Context: `{ state = { deadkey = "U+00B4" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+00B4" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+00E1)` | type á (U+00E1, latin small letter a with acute) |  |
| `Shift-A` | `unicode(U+00C1)` | type Á (U+00C1, latin capital letter a with acute) |  |
| `C` | `unicode(U+0107)` | type ć (U+0107, latin small letter c with acute) |  |
| `Shift-C` | `unicode(U+0106)` | type Ć (U+0106, latin capital letter c with acute) |  |
| `E` | `unicode(U+00E9)` | type é (U+00E9, latin small letter e with acute) |  |
| `Shift-E` | `unicode(U+00C9)` | type É (U+00C9, latin capital letter e with acute) |  |
| `G` | `unicode(U+01F5)` | type ǵ (U+01F5, latin small letter g with acute) |  |
| `Shift-G` | `unicode(U+01F4)` | type Ǵ (U+01F4, latin capital letter g with acute) |  |
| `I` | `unicode(U+00ED)` | type í (U+00ED, latin small letter i with acute) |  |
| `Shift-I` | `unicode(U+00CD)` | type Í (U+00CD, latin capital letter i with acute) |  |
| `M` | `unicode(U+1E3F)` | type ḿ (U+1E3F, latin small letter m with acute) |  |
| `Shift-M` | `unicode(U+1E3E)` | type Ḿ (U+1E3E, latin capital letter m with acute) |  |
| `N` | `unicode(U+0144)` | type ń (U+0144, latin small letter n with acute) |  |
| `Shift-N` | `unicode(U+0143)` | type Ń (U+0143, latin capital letter n with acute) |  |
| `O` | `unicode(U+00F3)` | type ó (U+00F3, latin small letter o with acute) |  |
| `Shift-O` | `unicode(U+00D3)` | type Ó (U+00D3, latin capital letter o with acute) |  |
| `P` | `unicode(U+1E55)` | type ṕ (U+1E55, latin small letter p with acute) |  |
| `Shift-P` | `unicode(U+1E54)` | type Ṕ (U+1E54, latin capital letter p with acute) |  |
| `R` | `unicode(U+0155)` | type ŕ (U+0155, latin small letter r with acute) |  |
| `Shift-R` | `unicode(U+0154)` | type Ŕ (U+0154, latin capital letter r with acute) |  |
| `S` | `unicode(U+015B)` | type ś (U+015B, latin small letter s with acute) |  |
| `Shift-S` | `unicode(U+015A)` | type Ś (U+015A, latin capital letter s with acute) |  |
| `W` | `unicode(U+1E83)` | type ẃ (U+1E83, latin small letter w with acute) |  |
| `Shift-W` | `unicode(U+1E82)` | type Ẃ (U+1E82, latin capital letter w with acute) |  |
| `Y` | `unicode(U+00FD)` | type ý (U+00FD, latin small letter y with acute) |  |
| `Shift-Y` | `unicode(U+00DD)` | type Ý (U+00DD, latin capital letter y with acute) |  |
| `Z` | `unicode(U+017A)` | type ź (U+017A, latin small letter z with acute) |  |
| `Shift-Z` | `unicode(U+0179)` | type Ź (U+0179, latin capital letter z with acute) |  |

### ABC Extended layout: after the modifier letter middle double grave accent dead key

Section: `deadkeys.abc.u030f` · Slot: `keymaps/10-deadkeys.toml` · position 5

Context: `{ state = { deadkey = ["U+030F", "U+02F5"] }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+02F5" } }`

Only U+02F5 is ever set (by the Option-character tables); U+030F is listed for completeness and never occurs.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+0201)` | type ȁ (U+0201, latin small letter a with double grave) |  |
| `Shift-A` | `unicode(U+0200)` | type Ȁ (U+0200, latin capital letter a with double grave) |  |
| `E` | `unicode(U+0205)` | type ȅ (U+0205, latin small letter e with double grave) |  |
| `Shift-E` | `unicode(U+0204)` | type Ȅ (U+0204, latin capital letter e with double grave) |  |
| `I` | `unicode(U+0209)` | type ȉ (U+0209, latin small letter i with double grave) |  |
| `Shift-I` | `unicode(U+0208)` | type Ȉ (U+0208, latin capital letter i with double grave) |  |
| `O` | `unicode(U+020D)` | type ȍ (U+020D, latin small letter o with double grave) |  |
| `Shift-O` | `unicode(U+020C)` | type Ȍ (U+020C, latin capital letter o with double grave) |  |
| `R` | `unicode(U+0211)` | type ȑ (U+0211, latin small letter r with double grave) |  |
| `Shift-R` | `unicode(U+0210)` | type Ȑ (U+0210, latin capital letter r with double grave) |  |
| `U` | `unicode(U+0215)` | type ȕ (U+0215, latin small letter u with double grave) |  |
| `Shift-U` | `unicode(U+0214)` | type Ȕ (U+0214, latin capital letter u with double grave) |  |

### ABC Extended layout: after the diaeresis dead key

Section: `deadkeys.abc.u00a8` · Slot: `keymaps/10-deadkeys.toml` · position 6

Context: `{ state = { deadkey = "U+00A8" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+00A8" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+00E4)` | type ä (U+00E4, latin small letter a with diaeresis) |  |
| `Shift-A` | `unicode(U+00C4)` | type Ä (U+00C4, latin capital letter a with diaeresis) |  |
| `E` | `unicode(U+00EB)` | type ë (U+00EB, latin small letter e with diaeresis) |  |
| `Shift-E` | `unicode(U+00CB)` | type Ë (U+00CB, latin capital letter e with diaeresis) |  |
| `H` | `unicode(U+1E27)` | type ḧ (U+1E27, latin small letter h with diaeresis) |  |
| `Shift-H` | `unicode(U+1E26)` | type Ḧ (U+1E26, latin capital letter h with diaeresis) |  |
| `I` | `unicode(U+00EF)` | type ï (U+00EF, latin small letter i with diaeresis) |  |
| `Shift-I` | `unicode(U+00CF)` | type Ï (U+00CF, latin capital letter i with diaeresis) |  |
| `O` | `unicode(U+00F6)` | type ö (U+00F6, latin small letter o with diaeresis) |  |
| `Shift-O` | `unicode(U+00D6)` | type Ö (U+00D6, latin capital letter o with diaeresis) |  |
| `T` | `unicode(U+1E97)` | type ẗ (U+1E97, latin small letter t with diaeresis) |  |
| `Shift-T` | `[unicode(U+0054), unicode(U+0308)]` | type T (U+0054) followed by U+0308 (combining diaeresis) |  |
| `U` | `unicode(U+00FC)` | type ü (U+00FC, latin small letter u with diaeresis) |  |
| `Shift-U` | `unicode(U+00DC)` | type Ü (U+00DC, latin capital letter u with diaeresis) |  |
| `W` | `unicode(U+1E85)` | type ẅ (U+1E85, latin small letter w with diaeresis) |  |
| `Shift-W` | `unicode(U+1E84)` | type Ẅ (U+1E84, latin capital letter w with diaeresis) |  |
| `X` | `unicode(U+1E8D)` | type ẍ (U+1E8D, latin small letter x with diaeresis) |  |
| `Shift-X` | `unicode(U+1E8C)` | type Ẍ (U+1E8C, latin capital letter x with diaeresis) |  |
| `Y` | `unicode(U+00FF)` | type ÿ (U+00FF, latin small letter y with diaeresis) |  |
| `Shift-Y` | `unicode(U+0178)` | type Ÿ (U+0178, latin capital letter y with diaeresis) |  |

### ABC Extended layout: after the modifier letter apostrophe dead key

Section: `deadkeys.abc.u02bc` · Slot: `keymaps/10-deadkeys.toml` · position 7

Context: `{ state = { deadkey = "U+02BC" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+02BC" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `O` | `unicode(U+01A1)` | type ơ (U+01A1, latin small letter o with horn) |  |
| `Shift-O` | `unicode(U+01A0)` | type Ơ (U+01A0, latin capital letter o with horn) |  |
| `U` | `unicode(U+01B0)` | type ư (U+01B0, latin small letter u with horn) |  |
| `Shift-U` | `unicode(U+01AF)` | type Ư (U+01AF, latin capital letter u with horn) |  |

### ABC Extended layout: after the comma dead key

Section: `deadkeys.abc.u002c` · Slot: `keymaps/10-deadkeys.toml` · position 8

Context: `{ state = { deadkey = "U+002C" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+002C" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `S` | `unicode(U+0219)` | type ș (U+0219, latin small letter s with comma below) |  |
| `Shift-S` | `unicode(U+0218)` | type Ș (U+0218, latin capital letter s with comma below) |  |
| `T` | `unicode(U+021B)` | type ț (U+021B, latin small letter t with comma below) |  |
| `Shift-T` | `unicode(U+021A)` | type Ț (U+021A, latin capital letter t with comma below) |  |
