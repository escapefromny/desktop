# Option characters: U.S.

Active when `option_chars = "us"` (cabbie's default; divergence D4 in README.md). Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Option characters, U.S. layout

Section: `optchars.us` · Slot: `keymaps/15-option-chars.toml` · position 2

Context: `{ context = "gui", setting = { option_chars = "us" } }`

Test: `{ app = "org.gnome.Calculator", setting = { option_chars = "us" } }`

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
| `Option-5` | `unicode(U+221E)` | type ∞ (U+221E, infinity) |  |
| `Shift-Option-5` | `unicode(U+FB01)` | type ﬁ (U+FB01, latin small ligature fi) |  |
| `Option-6` | `unicode(U+00A7)` | type § (U+00A7, section sign) |  |
| `Shift-Option-6` | `unicode(U+FB02)` | type ﬂ (U+FB02, latin small ligature fl) |  |
| `Option-7` | `unicode(U+00B6)` | type ¶ (U+00B6, pilcrow sign) |  |
| `Shift-Option-7` | `unicode(U+2021)` | type ‡ (U+2021, double dagger) |  |
| `Option-8` | `unicode(U+2022)` | type • (U+2022, bullet) |  |
| `Shift-Option-8` | `unicode(U+00B0)` | type ° (U+00B0, degree sign) |  |
| `Option-9` | `unicode(U+00AA)` | type ª (U+00AA, feminine ordinal indicator) |  |
| `Shift-Option-9` | `unicode(U+00B7)` | type · (U+00B7, middle dot) |  |
| `Option-A` | `unicode(U+00E5)` | type å (U+00E5, latin small letter a with ring above) |  |
| `Shift-Option-A` | `unicode(U+00C5)` | type Å (U+00C5, latin capital letter a with ring above) |  |
| `Option-Apostrophe` | `unicode(U+00E6)` | type æ (U+00E6, latin small letter ae) |  |
| `Shift-Option-Apostrophe` | `unicode(U+00C6)` | type Æ (U+00C6, latin capital letter ae) |  |
| `Option-B` | `unicode(U+222B)` | type ∫ (U+222B, integral) |  |
| `Shift-Option-B` | `unicode(U+0131)` | type ı (U+0131, latin small letter dotless i) |  |
| `Option-Backslash` | `unicode(U+00AB)` | type « (U+00AB, left-pointing double angle quotation mark) |  |
| `Shift-Option-Backslash` | `unicode(U+00BB)` | type » (U+00BB, right-pointing double angle quotation mark) |  |
| `Option-C` | `unicode(U+00E7)` | type ç (U+00E7, latin small letter c with cedilla) |  |
| `Shift-Option-C` | `unicode(U+00C7)` | type Ç (U+00C7, latin capital letter c with cedilla) |  |
| `Option-Comma` | `unicode(U+2264)` | type ≤ (U+2264, less-than or equal to) |  |
| `Shift-Option-Comma` | `unicode(U+00AF)` | type ¯ (U+00AF, macron) |  |
| `Option-D` | `unicode(U+2202)` | type ∂ (U+2202, partial differential) |  |
| `Shift-Option-D` | `unicode(U+00CE)` | type Î (U+00CE, latin capital letter i with circumflex) |  |
| `Option-Dot` | `unicode(U+2265)` | type ≥ (U+2265, greater-than or equal to) |  |
| `Shift-Option-Dot` | `unicode(U+02D8)` | type ˘ (U+02D8, breve) |  |
| `Option-E` | `[unicode(U+00B4), Shift-Left, set(deadkey="U+00B4")]` | dead key: type U+00B4 (acute accent), select it, arm it |  |
| `Shift-Option-E` | `unicode(U+00B4)` | type ´ (U+00B4, acute accent) |  |
| `Option-Equal` | `unicode(U+2260)` | type ≠ (U+2260, not equal to) |  |
| `Shift-Option-Equal` | `unicode(U+00B1)` | type ± (U+00B1, plus-minus sign) |  |
| `Option-F` | `unicode(U+0192)` | type ƒ (U+0192, latin small letter f with hook) |  |
| `Shift-Option-F` | `unicode(U+00CF)` | type Ï (U+00CF, latin capital letter i with diaeresis) |  |
| `Option-G` | `unicode(U+00A9)` | type © (U+00A9, copyright sign) |  |
| `Shift-Option-G` | `unicode(U+02DD)` | type ˝ (U+02DD, double acute accent) |  |
| `Option-Grave` | `[unicode(U+0060), Shift-Left, set(deadkey="U+0060")]` | dead key: type U+0060 (grave accent), select it, arm it |  |
| `Shift-Option-Grave` | `unicode(U+0060)` | type grave (U+0060, grave accent) |  |
| `Option-H` | `unicode(U+02D9)` | type ˙ (U+02D9, dot above) |  |
| `Shift-Option-H` | `unicode(U+00D3)` | type Ó (U+00D3, latin capital letter o with acute) |  |
| `Option-I` | `[unicode(U+02C6), Shift-Left, set(deadkey="U+02C6")]` | dead key: type U+02C6 (modifier letter circumflex accent), select it, arm it |  |
| `Shift-Option-I` | `unicode(U+02C6)` | type ˆ (U+02C6, modifier letter circumflex accent) |  |
| `Option-J` | `unicode(U+2206)` | type ∆ (U+2206, increment) |  |
| `Shift-Option-J` | `unicode(U+00D4)` | type Ô (U+00D4, latin capital letter o with circumflex) |  |
| `Option-K` | `unicode(U+02DA)` | type ˚ (U+02DA, ring above) |  |
| `Shift-Option-K` | `[notify(font_hint), unicode(U+F000)]` | type U+F000 (the Apple logo, at the private-use point a non-Apple font puts it; Apple's fonts use U+F8FF, which is not typed) and notify that it shows only with a font that has the glyph | Notification action is not in keys.md (gaps.md G6). |
| `Option-L` | `unicode(U+00AC)` | type ¬ (U+00AC, not sign) |  |
| `Shift-Option-L` | `unicode(U+00D2)` | type Ò (U+00D2, latin capital letter o with grave) |  |
| `Option-LeftBrace` | `unicode(U+201C)` | type “ (U+201C, left double quotation mark) |  |
| `Shift-Option-LeftBrace` | `unicode(U+201D)` | type ” (U+201D, right double quotation mark) |  |
| `Option-M` | `unicode(U+00B5)` | type µ (U+00B5, micro sign) |  |
| `Shift-Option-M` | `unicode(U+00C2)` | type Â (U+00C2, latin capital letter a with circumflex) |  |
| `Option-Minus` | `unicode(U+2013)` | type – (U+2013, en dash) |  |
| `Shift-Option-Minus` | `unicode(U+2014)` | type — (U+2014, em dash) |  |
| `Option-N` | `[unicode(U+02DC), Shift-Left, set(deadkey="U+02DC")]` | dead key: type U+02DC (small tilde), select it, arm it |  |
| `Shift-Option-N` | `unicode(U+02DC)` | type ˜ (U+02DC, small tilde) |  |
| `Option-O` | `unicode(U+00F8)` | type ø (U+00F8, latin small letter o with stroke) |  |
| `Shift-Option-O` | `unicode(U+00D8)` | type Ø (U+00D8, latin capital letter o with stroke) |  |
| `Option-P` | `unicode(U+03C0)` | type π (U+03C0, greek small letter pi) |  |
| `Shift-Option-P` | `unicode(U+220F)` | type ∏ (U+220F, n-ary product) |  |
| `Option-Q` | `unicode(U+0153)` | type œ (U+0153, latin small ligature oe) |  |
| `Shift-Option-Q` | `unicode(U+0152)` | type Œ (U+0152, latin capital ligature oe) |  |
| `Option-R` | `unicode(U+00AE)` | type ® (U+00AE, registered sign) |  |
| `Shift-Option-R` | `unicode(U+2030)` | type ‰ (U+2030, per mille sign) |  |
| `Option-RightBrace` | `unicode(U+2018)` | type ‘ (U+2018, left single quotation mark) |  |
| `Shift-Option-RightBrace` | `unicode(U+2019)` | type ’ (U+2019, right single quotation mark) |  |
| `Option-S` | `unicode(U+00DF)` | type ß (U+00DF, latin small letter sharp s) |  |
| `Shift-Option-S` | `unicode(U+00CD)` | type Í (U+00CD, latin capital letter i with acute) |  |
| `Option-Semicolon` | `unicode(U+2026)` | type … (U+2026, horizontal ellipsis) |  |
| `Shift-Option-Semicolon` | `unicode(U+00DA)` | type Ú (U+00DA, latin capital letter u with acute) |  |
| `Option-Slash` | `unicode(U+00F7)` | type ÷ (U+00F7, division sign) |  |
| `Shift-Option-Slash` | `unicode(U+00BF)` | type ¿ (U+00BF, inverted question mark) |  |
| `Option-T` | `unicode(U+2020)` | type † (U+2020, dagger) |  |
| `Shift-Option-T` | `unicode(U+02C7)` | type ˇ (U+02C7, caron) |  |
| `Option-U` | `[unicode(U+00A8), Shift-Left, set(deadkey="U+00A8")]` | dead key: type U+00A8 (diaeresis), select it, arm it |  |
| `Shift-Option-U` | `unicode(U+00A8)` | type ¨ (U+00A8, diaeresis) |  |
| `Option-V` | `unicode(U+221A)` | type √ (U+221A, square root) |  |
| `Shift-Option-V` | `unicode(U+25CA)` | type ◊ (U+25CA, lozenge) |  |
| `Option-W` | `unicode(U+2211)` | type ∑ (U+2211, n-ary summation) |  |
| `Shift-Option-W` | `unicode(U+201E)` | type „ (U+201E, double low-9 quotation mark) |  |
| `Option-X` | `unicode(U+2248)` | type ≈ (U+2248, almost equal to) |  |
| `Shift-Option-X` | `unicode(U+02DB)` | type ˛ (U+02DB, ogonek) |  |
| `Option-Y` | `unicode(U+00A5)` | type ¥ (U+00A5, yen sign) |  |
| `Shift-Option-Y` | `unicode(U+00C1)` | type Á (U+00C1, latin capital letter a with acute) |  |
| `Option-Z` | `unicode(U+03A9)` | type Ω (U+03A9, greek capital letter omega) |  |
| `Shift-Option-Z` | `unicode(U+00B8)` | type ¸ (U+00B8, cedilla) |  |
