# Dead keys: ABC Extended layout, part 2

What the next key types while an ABC Extended accent is pending. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### ABC Extended layout: after the macron dead key

Section: `deadkeys.abc.u00af` · Slot: `keymaps/10-deadkeys.toml` · position 9

Context: `{ state = { deadkey = "U+00AF" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+00AF" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+0101)` | type ā (U+0101, latin small letter a with macron) |  |
| `Shift-A` | `unicode(U+0100)` | type Ā (U+0100, latin capital letter a with macron) |  |
| `E` | `unicode(U+0113)` | type ē (U+0113, latin small letter e with macron) |  |
| `Shift-E` | `unicode(U+0112)` | type Ē (U+0112, latin capital letter e with macron) |  |
| `G` | `unicode(U+1E21)` | type ḡ (U+1E21, latin small letter g with macron) |  |
| `Shift-G` | `unicode(U+1E20)` | type Ḡ (U+1E20, latin capital letter g with macron) |  |
| `I` | `unicode(U+012B)` | type ī (U+012B, latin small letter i with macron) |  |
| `Shift-I` | `unicode(U+012A)` | type Ī (U+012A, latin capital letter i with macron) |  |
| `L` | `[unicode(U+006C), unicode(U+0304), unicode(U+0323)]` | type l (U+006C) followed by U+0304 (combining macron) and U+0323 (combining dot below) |  |
| `Shift-L` | `[unicode(U+004C), unicode(U+0304), unicode(U+0323)]` | type L (U+004C) followed by U+0304 (combining macron) and U+0323 (combining dot below) |  |
| `O` | `unicode(U+014D)` | type ō (U+014D, latin small letter o with macron) |  |
| `Shift-O` | `unicode(U+014C)` | type Ō (U+014C, latin capital letter o with macron) |  |
| `R` | `[unicode(U+0072), unicode(U+0304), unicode(U+0323)]` | type r (U+0072) followed by U+0304 (combining macron) and U+0323 (combining dot below) |  |
| `Shift-R` | `[unicode(U+0052), unicode(U+0304), unicode(U+0323)]` | type R (U+0052) followed by U+0304 (combining macron) and U+0323 (combining dot below) |  |
| `S` | `[unicode(U+0073), unicode(U+0304)]` | type s (U+0073) followed by U+0304 (combining macron) |  |
| `Shift-S` | `[unicode(U+0053), unicode(U+0304)]` | type S (U+0053) followed by U+0304 (combining macron) |  |
| `V` | `unicode(U+01D6)` | type ǖ (U+01D6, latin small letter u with diaeresis and macron) |  |
| `Shift-V` | `unicode(U+01D5)` | type Ǖ (U+01D5, latin capital letter u with diaeresis and macron) |  |
| `Y` | `unicode(U+0233)` | type ȳ (U+0233, latin small letter y with macron) |  |
| `Shift-Y` | `unicode(U+0232)` | type Ȳ (U+0232, latin capital letter y with macron) |  |
| `Z` | `[unicode(U+007A), unicode(U+0304)]` | type z (U+007A) followed by U+0304 (combining macron) |  |
| `Shift-Z` | `[unicode(U+005A), unicode(U+0304)]` | type Z (U+005A) followed by U+0304 (combining macron) |  |

### ABC Extended layout: after the latin small letter top half o dead key

Section: `deadkeys.abc.u0311` · Slot: `keymaps/10-deadkeys.toml` · position 10

Context: `{ state = { deadkey = ["U+0311", "U+1D16"] }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+1D16" } }`

Only U+1D16 is ever set (by the Option-character tables); U+0311 is listed for completeness and never occurs.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+0203)` | type ȃ (U+0203, latin small letter a with inverted breve) |  |
| `Shift-A` | `unicode(U+0202)` | type Ȃ (U+0202, latin capital letter a with inverted breve) |  |
| `E` | `unicode(U+0207)` | type ȇ (U+0207, latin small letter e with inverted breve) |  |
| `Shift-E` | `unicode(U+0206)` | type Ȇ (U+0206, latin capital letter e with inverted breve) |  |
| `I` | `unicode(U+020B)` | type ȋ (U+020B, latin small letter i with inverted breve) |  |
| `Shift-I` | `unicode(U+020A)` | type Ȋ (U+020A, latin capital letter i with inverted breve) |  |
| `O` | `unicode(U+020F)` | type ȏ (U+020F, latin small letter o with inverted breve) |  |
| `Shift-O` | `unicode(U+020E)` | type Ȏ (U+020E, latin capital letter o with inverted breve) |  |
| `R` | `unicode(U+0213)` | type ȓ (U+0213, latin small letter r with inverted breve) |  |
| `Shift-R` | `unicode(U+0212)` | type Ȓ (U+0212, latin capital letter r with inverted breve) |  |
| `U` | `unicode(U+0217)` | type ȗ (U+0217, latin small letter u with inverted breve) |  |
| `Shift-U` | `unicode(U+0216)` | type Ȗ (U+0216, latin capital letter u with inverted breve) |  |

### ABC Extended layout: after the modifier letter low tilde dead key

Section: `deadkeys.abc.u0330` · Slot: `keymaps/10-deadkeys.toml` · position 11

Context: `{ state = { deadkey = ["U+0330", "U+02F7"] }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+02F7" } }`

Only U+02F7 is ever set (by the Option-character tables); U+0330 is listed for completeness and never occurs.

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `E` | `unicode(U+1E1B)` | type ḛ (U+1E1B, latin small letter e with tilde below) |  |
| `Shift-E` | `unicode(U+1E1A)` | type Ḛ (U+1E1A, latin capital letter e with tilde below) |  |
| `I` | `unicode(U+1E2D)` | type ḭ (U+1E2D, latin small letter i with tilde below) |  |
| `Shift-I` | `unicode(U+1E2C)` | type Ḭ (U+1E2C, latin capital letter i with tilde below) |  |
| `U` | `unicode(U+1E75)` | type ṵ (U+1E75, latin small letter u with tilde below) |  |
| `Shift-U` | `unicode(U+1E74)` | type Ṵ (U+1E74, latin capital letter u with tilde below) |  |

### ABC Extended layout: after the caret dead key

Section: `deadkeys.abc.u2038` · Slot: `keymaps/10-deadkeys.toml` · position 12

Context: `{ state = { deadkey = "U+2038" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+2038" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `D` | `unicode(U+1E13)` | type ḓ (U+1E13, latin small letter d with circumflex below) |  |
| `Shift-D` | `unicode(U+1E12)` | type Ḓ (U+1E12, latin capital letter d with circumflex below) |  |
| `E` | `unicode(U+1E19)` | type ḙ (U+1E19, latin small letter e with circumflex below) |  |
| `Shift-E` | `unicode(U+1E18)` | type Ḙ (U+1E18, latin capital letter e with circumflex below) |  |
| `L` | `unicode(U+1E3D)` | type ḽ (U+1E3D, latin small letter l with circumflex below) |  |
| `Shift-L` | `unicode(U+1E3C)` | type Ḽ (U+1E3C, latin capital letter l with circumflex below) |  |
| `N` | `unicode(U+1E4B)` | type ṋ (U+1E4B, latin small letter n with circumflex below) |  |
| `Shift-N` | `unicode(U+1E4A)` | type Ṋ (U+1E4A, latin capital letter n with circumflex below) |  |
| `T` | `unicode(U+1E71)` | type ṱ (U+1E71, latin small letter t with circumflex below) |  |
| `Shift-T` | `unicode(U+1E70)` | type Ṱ (U+1E70, latin capital letter t with circumflex below) |  |
| `U` | `unicode(U+1E77)` | type ṷ (U+1E77, latin small letter u with circumflex below) |  |
| `Shift-U` | `unicode(U+1E76)` | type Ṷ (U+1E76, latin capital letter u with circumflex below) |  |

### ABC Extended layout: after the modifier letter low macron dead key

Section: `deadkeys.abc.u02cd` · Slot: `keymaps/10-deadkeys.toml` · position 13

Context: `{ state = { deadkey = "U+02CD" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+02CD" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `B` | `unicode(U+1E07)` | type ḇ (U+1E07, latin small letter b with line below) |  |
| `Shift-B` | `unicode(U+1E06)` | type Ḇ (U+1E06, latin capital letter b with line below) |  |
| `D` | `unicode(U+1E0F)` | type ḏ (U+1E0F, latin small letter d with line below) |  |
| `Shift-D` | `unicode(U+1E0E)` | type Ḏ (U+1E0E, latin capital letter d with line below) |  |
| `H` | `unicode(U+1E96)` | type ẖ (U+1E96, latin small letter h with line below) |  |
| `Shift-H` | `[unicode(U+0048), unicode(U+0331)]` | type H (U+0048) followed by U+0331 (combining macron below) |  |
| `K` | `unicode(U+1E35)` | type ḵ (U+1E35, latin small letter k with line below) |  |
| `Shift-K` | `unicode(U+1E34)` | type Ḵ (U+1E34, latin capital letter k with line below) |  |
| `L` | `unicode(U+1E3B)` | type ḻ (U+1E3B, latin small letter l with line below) |  |
| `Shift-L` | `unicode(U+1E3A)` | type Ḻ (U+1E3A, latin capital letter l with line below) |  |
| `N` | `unicode(U+1E49)` | type ṉ (U+1E49, latin small letter n with line below) |  |
| `Shift-N` | `unicode(U+1E48)` | type Ṉ (U+1E48, latin capital letter n with line below) |  |
| `R` | `unicode(U+1E5F)` | type ṟ (U+1E5F, latin small letter r with line below) |  |
| `Shift-R` | `unicode(U+1E5E)` | type Ṟ (U+1E5E, latin capital letter r with line below) |  |
| `T` | `unicode(U+1E6F)` | type ṯ (U+1E6F, latin small letter t with line below) |  |
| `Shift-T` | `unicode(U+1E6E)` | type Ṯ (U+1E6E, latin capital letter t with line below) |  |
| `Z` | `unicode(U+1E95)` | type ẕ (U+1E95, latin small letter z with line below) |  |
| `Shift-Z` | `unicode(U+1E94)` | type Ẕ (U+1E94, latin capital letter z with line below) |  |

### ABC Extended layout: after the double acute accent dead key

Section: `deadkeys.abc.u02dd` · Slot: `keymaps/10-deadkeys.toml` · position 14

Context: `{ state = { deadkey = "U+02DD" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+02DD" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `O` | `unicode(U+0151)` | type ő (U+0151, latin small letter o with double acute) |  |
| `Shift-O` | `unicode(U+0150)` | type Ő (U+0150, latin capital letter o with double acute) |  |
| `U` | `unicode(U+0171)` | type ű (U+0171, latin small letter u with double acute) |  |
| `Shift-U` | `unicode(U+0170)` | type Ű (U+0170, latin capital letter u with double acute) |  |

### ABC Extended layout: after the ring above dead key

Section: `deadkeys.abc.u02da` · Slot: `keymaps/10-deadkeys.toml` · position 15

Context: `{ state = { deadkey = "U+02DA" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+02DA" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `A` | `unicode(U+00E5)` | type å (U+00E5, latin small letter a with ring above) |  |
| `Shift-A` | `unicode(U+00C5)` | type Å (U+00C5, latin capital letter a with ring above) |  |
| `E` | `[unicode(U+0065), unicode(U+030A)]` | type e (U+0065) followed by U+030A (combining ring above) |  |
| `Shift-E` | `[unicode(U+0045), unicode(U+030A)]` | type E (U+0045) followed by U+030A (combining ring above) |  |
| `O` | `[unicode(U+006F), unicode(U+030A)]` | type o (U+006F) followed by U+030A (combining ring above) |  |
| `Shift-O` | `[unicode(U+004F), unicode(U+030A)]` | type O (U+004F) followed by U+030A (combining ring above) |  |
| `U` | `unicode(U+016F)` | type ů (U+016F, latin small letter u with ring above) |  |
| `Shift-U` | `unicode(U+016E)` | type Ů (U+016E, latin capital letter u with ring above) |  |
| `W` | `unicode(U+1E98)` | type ẘ (U+1E98, latin small letter w with ring above) |  |
| `Shift-W` | `[unicode(U+0057), unicode(U+030A)]` | type W (U+0057) followed by U+030A (combining ring above) |  |
| `Y` | `unicode(U+1E99)` | type ẙ (U+1E99, latin small letter y with ring above) |  |
| `Shift-Y` | `[unicode(U+0059), unicode(U+030A)]` | type Y (U+0059) followed by U+030A (combining ring above) |  |

### ABC Extended layout: after the hyphen-minus dead key

Section: `deadkeys.abc.u002d` · Slot: `keymaps/10-deadkeys.toml` · position 16

Context: `{ state = { deadkey = "U+002D" }, setting = { option_chars = "abc" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "abc" }, state = { deadkey = "U+002D" } }`

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `B` | `unicode(U+0180)` | type ƀ (U+0180, latin small letter b with stroke) |  |
| `D` | `unicode(U+0111)` | type đ (U+0111, latin small letter d with stroke) |  |
| `Shift-D` | `unicode(U+0110)` | type Đ (U+0110, latin capital letter d with stroke) |  |
| `G` | `unicode(U+01E5)` | type ǥ (U+01E5, latin small letter g with stroke) |  |
| `Shift-G` | `unicode(U+01E4)` | type Ǥ (U+01E4, latin capital letter g with stroke) |  |
| `H` | `unicode(U+0127)` | type ħ (U+0127, latin small letter h with stroke) |  |
| `Shift-H` | `unicode(U+0126)` | type Ħ (U+0126, latin capital letter h with stroke) |  |
| `I` | `unicode(U+0268)` | type ɨ (U+0268, latin small letter i with stroke) |  |
| `Shift-I` | `unicode(U+0197)` | type Ɨ (U+0197, latin capital letter i with stroke) |  |
| `L` | `unicode(U+0142)` | type ł (U+0142, latin small letter l with stroke) |  |
| `Shift-L` | `unicode(U+0141)` | type Ł (U+0141, latin capital letter l with stroke) |  |
| `O` | `unicode(U+0275)` | type ɵ (U+0275, latin small letter barred o) |  |
| `Shift-O` | `unicode(U+019F)` | type Ɵ (U+019F, latin capital letter o with middle tilde) |  |
| `T` | `unicode(U+0167)` | type ŧ (U+0167, latin small letter t with stroke) |  |
| `Shift-T` | `unicode(U+0166)` | type Ŧ (U+0166, latin capital letter t with stroke) |  |
| `U` | `unicode(U+0289)` | type ʉ (U+0289, latin small letter u bar) |  |
| `Z` | `unicode(U+01B6)` | type ƶ (U+01B6, latin small letter z with stroke) |  |
| `Shift-Z` | `unicode(U+01B5)` | type Ƶ (U+01B5, latin capital letter z with stroke) |  |
