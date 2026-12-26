"""Translating between the reference keymapper's keys and cabbie's terms.

The reference keymapper sees keys after its own modmaps have run, so its
keymaps name the keys those modmaps produce. cabbie names roles instead.
The tables here follow keys-defaults.md, "Describing Toshy behavior in
cabbie terms": the Cmd role arrives as Right Ctrl; the Ctrl role arrives as
Left Super in GUI apps and as Left Ctrl in terminals; Option arrives as
Left Alt and Right Option as Right Alt.

Output is written the way `cabbie test` writes it (docs/cabbie-test.md):
chords with the modifiers `Ctrl Alt Shift Super AltGr`, in that order, and
kernel key names.
"""

import re

GUI = "gui"
TERMINAL = "terminal"
REMOTE = "remote"
KINDS = (GUI, TERMINAL, REMOTE)

# Role forms in the order `cabbie test` writes a combo.
ROLE_ORDER = (
    "Cmd", "Option", "Ctrl", "Shift", "Fn",
    "LCmd", "LOption", "LCtrl", "LShift",
    "RCmd", "ROption", "RCtrl", "RShift",
)

# The role each form belongs to: a combo may name only one form of each.
ROLE_BASE = {r: r[1:] if r[0] in "LR" else r for r in ROLE_ORDER}

OUTPUT_MOD_ORDER = ("Ctrl", "Alt", "Shift", "Super", "AltGr")

# What each modifier key reads as in cabbie's output.
OUTPUT_MOD_OF_KEY = {
    "LEFTCTRL": "Ctrl", "RIGHTCTRL": "Ctrl",
    "LEFTALT": "Alt", "RIGHTALT": "AltGr",
    "LEFTSHIFT": "Shift", "RIGHTSHIFT": "Shift",
    "LEFTMETA": "Super", "RIGHTMETA": "Super",
}

MODIFIER_KEYS = frozenset(OUTPUT_MOD_OF_KEY) | {"FN"}

# The key the reference keymapper sees for each role form, per context.
_FORWARD_COMMON = {
    "Cmd": "RIGHTCTRL", "LCmd": "RIGHTCTRL", "RCmd": "RIGHTCTRL",
    "Option": "LEFTALT", "LOption": "LEFTALT", "ROption": "RIGHTALT",
    "Shift": "LEFTSHIFT", "LShift": "LEFTSHIFT", "RShift": "RIGHTSHIFT",
    "Fn": "FN",
}
FORWARD = {
    GUI: dict(_FORWARD_COMMON, Ctrl="LEFTMETA", LCtrl="LEFTMETA"),
    TERMINAL: dict(_FORWARD_COMMON, Ctrl="LEFTCTRL", LCtrl="LEFTCTRL"),
}

# The role form a key seen by the reference keymapper stands for. Keys
# missing here (Left Ctrl in GUI apps, either Super in terminals, Right
# Super anywhere) cannot be reached from a Mac shortcut.
_REVERSE_COMMON = {
    "RIGHTCTRL": "Cmd", "LEFTALT": "Option", "RIGHTALT": "ROption",
    "LEFTSHIFT": "Shift", "RIGHTSHIFT": "RShift", "FN": "Fn",
}
REVERSE = {
    GUI: dict(_REVERSE_COMMON, LEFTMETA="Ctrl"),
    TERMINAL: dict(_REVERSE_COMMON, LEFTCTRL="Ctrl"),
}


def mac_step(roles, key):
    """`cabbie test`'s canonical Mac-terms combo: roles in ROLE_ORDER, then
    the key."""
    unknown = set(roles) - set(ROLE_ORDER)
    if unknown:
        raise ValueError(f"unknown role(s): {', '.join(sorted(unknown))}")
    ordered = [r for r in ROLE_ORDER if r in roles]
    return "-".join(ordered + [key])


def roles_for_keys(keys, kind):
    """The role forms a set of held keys (kernel names) stands for in a
    context of `kind`, or None when some key has no role there or two keys
    name the same role."""
    table = REVERSE.get(kind)
    if table is None:
        return None
    roles = set()
    bases = set()
    for k in keys:
        role = table.get(k)
        if role is None:
            return None
        base = ROLE_BASE[role]
        if base in bases:
            return None
        bases.add(base)
        roles.add(role)
    return roles


def keys_for_roles(roles, kind):
    """The keys (kernel names) the reference keymapper sees for these role
    forms in a context of `kind`, or None when one has no key there."""
    table = FORWARD.get(kind)
    if table is None:
        return None
    keys = set()
    for r in roles:
        k = table.get(r)
        if k is None:
            return None
        keys.add(k)
    return frozenset(keys)


def parse_mac_step(step):
    """Splits `Shift-Cmd-N` into ({roles}, key). Raises ValueError."""
    parts = step.split("-")
    # A trailing empty part means the key itself is `-` written as MINUS;
    # cabbie never writes that, so treat it as malformed.
    if not parts or not parts[-1]:
        raise ValueError(f"malformed combo: {step!r}")
    roles, key = parts[:-1], parts[-1]
    for r in roles:
        if r not in ROLE_ORDER:
            raise ValueError(f"unknown role {r!r} in {step!r}")
    if len(set(roles)) != len(roles):
        raise ValueError(f"repeated role in {step!r}")
    return set(roles), key


def chord_token(mods, key):
    """An output token: output modifiers in cabbie's order, then the key."""
    unknown = set(mods) - set(OUTPUT_MOD_ORDER)
    if unknown:
        raise ValueError(f"unknown output modifier(s): {', '.join(sorted(unknown))}")
    return "-".join([m for m in OUTPUT_MOD_ORDER if m in mods] + [key])


def passthrough_token(held_keys, key):
    """The token for `key` pressed with `held_keys` (kernel names) down and
    no remapping: each held modifier key as the output modifier it reads as."""
    mods = set()
    for k in held_keys:
        m = OUTPUT_MOD_OF_KEY.get(k)
        if m is None:
            raise ValueError(f"{k} is not an output modifier key")
        mods.add(m)
    return chord_token(mods, key)


# The US layout, as cabbie's `text` action types it.
_PUNCT = {
    "`": ("GRAVE", False), "~": ("GRAVE", True),
    "-": ("MINUS", False), "_": ("MINUS", True),
    "=": ("EQUAL", False), "+": ("EQUAL", True),
    "[": ("LEFTBRACE", False), "{": ("LEFTBRACE", True),
    "]": ("RIGHTBRACE", False), "}": ("RIGHTBRACE", True),
    "\\": ("BACKSLASH", False), "|": ("BACKSLASH", True),
    ";": ("SEMICOLON", False), ":": ("SEMICOLON", True),
    "'": ("APOSTROPHE", False), '"': ("APOSTROPHE", True),
    ",": ("COMMA", False), "<": ("COMMA", True),
    ".": ("DOT", False), ">": ("DOT", True),
    "/": ("SLASH", False), "?": ("SLASH", True),
    " ": ("SPACE", False), "\n": ("ENTER", False), "\t": ("TAB", False),
}
_SHIFTED_DIGITS = "!@#$%^&*()"


def us_stroke(ch):
    """(key, shifted) that types `ch` on the US layout, or None."""
    if "a" <= ch <= "z":
        return ch.upper(), False
    if "A" <= ch <= "Z":
        return ch, True
    if "0" <= ch <= "9":
        return ch, False
    if ch in _SHIFTED_DIGITS:
        return "1234567890"[_SHIFTED_DIGITS.index(ch)], True
    return _PUNCT.get(ch)


def unicode_tokens(text):
    """cabbie's IBus entry for each character: Ctrl-Shift-U, the code point
    in lower-case hex, Space."""
    tokens = []
    for ch in text:
        tokens.append("Ctrl-Shift-U")
        tokens.extend(us_stroke(d)[0] for d in format(ord(ch), "x"))
        tokens.append("SPACE")
    return tokens


def text_tokens(text):
    """Typing `text`: US-layout strokes for what the layout has, and
    Unicode entry for any other character (what the reference keymapper
    does for characters outside ASCII)."""
    tokens = []
    for ch in text:
        stroke = us_stroke(ch)
        if stroke is None:
            tokens.extend(unicode_tokens(ch))
        else:
            key, shifted = stroke
            tokens.append(chord_token({"Shift"} if shifted else set(), key))
    return tokens


_DEFINE = re.compile(r"^\s*#define\s+KEY_([A-Z0-9_]+)\s+(0x[0-9a-fA-F]+|\d+)\b", re.M)


def kernel_key_names(header_text):
    """code -> kernel key name (without `KEY_`) from the text of
    linux/input-event-codes.h. The first numeric definition of a code wins;
    definitions by name are aliases and are skipped."""
    names = {}
    for name, value in _DEFINE.findall(header_text):
        if name in ("MAX", "CNT", "MIN_INTERESTING", "RESERVED"):
            continue
        code = int(value, 0)
        names.setdefault(code, name)
    if not names:
        raise ValueError("no KEY_ definitions found")
    return names
