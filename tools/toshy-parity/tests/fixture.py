"""A miniature keymapper package and config, written for these tests.

It has the shape the loader expects of a real one (a config API module
that the config star-imports, key and modifier model modules, helper
modules with preference classes), and its API functions raise if they
are ever run: the loader must replace them.
"""

import os

KEYS = {
    "A": 30, "B": 48, "C": 46, "CAPSLOCK": 58, "E": 18, "ENTER": 28, "ESC": 1, "F4": 62,
    "H": 35, "I": 23, "J": 36, "K": 37, "KEY_1": 2, "KEY_9": 10, "LEFT_ALT": 56,
    "LEFT_CTRL": 29, "LEFT_META": 125, "LEFT_SHIFT": 42, "M": 50, "N": 49, "Q": 16,
    "RIGHT_ALT": 100, "RIGHT_CTRL": 97, "RIGHT_META": 126, "RIGHT_SHIFT": 54, "SPACE": 57,
    "T": 20, "TAB": 15, "U": 22, "V": 47, "X": 45, "Y": 21,
}

KEY_PY = "from enum import IntEnum\n\n\nclass Key(IntEnum):\n" + "".join(
    f"    {name} = {code}\n" for name, code in KEYS.items())

MODIFIER_PY = '''from .key import Key


class Modifier:
    _ALL = []

    def __init__(self, name, aliases, keys):
        self.name, self.aliases, self.keys = name, aliases, keys
        Modifier._ALL.append(self)

    def __str__(self):
        return self.aliases[0]

    @classmethod
    def all_aliases(cls):
        return [a for m in cls._ALL for a in m.aliases]

    @classmethod
    def from_alias(cls, alias):
        for m in cls._ALL:
            if alias in m.aliases:
                return m
        return None


Modifier("RCTL", ["RC"], [Key.RIGHT_CTRL])
Modifier("LCTL", ["LC"], [Key.LEFT_CTRL])
Modifier("CTL", ["C", "Ctrl"], [Key.LEFT_CTRL, Key.RIGHT_CTRL])
Modifier("RALT", ["RAlt"], [Key.RIGHT_ALT])
Modifier("LALT", ["LAlt"], [Key.LEFT_ALT])
Modifier("ALT", ["Alt"], [Key.LEFT_ALT, Key.RIGHT_ALT])
Modifier("SHF", ["Shift"], [Key.LEFT_SHIFT, Key.RIGHT_SHIFT])
Modifier("SUP", ["Super"], [Key.LEFT_META, Key.RIGHT_META])
'''

API_PY = '''from .models.key import Key
from .models.modifier import Modifier


class ComboHint:
    BIND = 1
    IGNORE = 3


bind = ComboHint.BIND
swallow = ComboHint.IGNORE
LETTERS_FOR_LEVEL3 = ["A", "B"]


def _never(*args, **kwargs):
    raise RuntimeError("the fixture API ran")


keymap = modmap = multipurpose_modmap = matchProps = C = sleep = _never
str_to_keystrokes = unicode_addr_to_keystrokes = unicode_str_to_keystrokes = MultiTap = _never


def setup_level3_combos_via_left_alt(when=None):
    for letter in LETTERS_FOR_LEVEL3:
        _never()


def timeouts(**kwargs):
    _never()
'''

PREFS_PY = '''import sqlite3

DEFAULT_MODE = "plain"


class Prefs:
    def __init__(self, path):
        self.focused = True
        self.mode = DEFAULT_MODE
        self.multi_lang = False
        self.conn = sqlite3.connect(path)
'''

ENV_PY = '''class EnvInfo:
    def collect(self):
        raise RuntimeError("the fixture helper ran")
'''

CONFIG_PY = '''import inspect
import os
import socket
import sqlite3
import subprocess

from km.api import *
from km.models.modifier import Modifier
from helpers.prefs import Prefs
from helpers.envinfo import EnvInfo

here = os.path.dirname(os.path.abspath(inspect.stack()[1][0].f_globals["__config__"]))
prefs = Prefs(os.path.join(here, "prefs.db"))
DESKTOP_ENV = EnvInfo().collect().get("DESKTOP_ENV", "none")

try:
    subprocess.run(["true"])
except FileNotFoundError:
    pass
try:
    open(OUTSIDE, "w").write("x")
except PermissionError:
    pass
try:
    socket.socket(socket.AF_UNIX).connect("/nonexistent-parity-socket")
except PermissionError:
    pass
try:
    sqlite3.connect(os.path.join(here, "settings.db"))
except sqlite3.OperationalError:
    pass

mode_on = False
is_term = matchProps(clas="^exampleterm$")
is_remote = matchProps(clas="^exampleremote$")


def refresh(ctx):
    global ctx_app_is_terminal, ctx_app_is_remote, ctx_kbd_is_apple, ctx_kbd_is_windows
    global ctx_ovl_extras
    ctx_app_is_terminal = is_term(ctx)
    ctx_app_is_remote = is_remote(ctx)
    ctx_kbd_is_apple = "apple" in ctx.device_name
    ctx_kbd_is_windows = "windows" in ctx.device_name
    ctx_ovl_extras = False
    return False


def toggle():
    global mode_on
    mode_on = not mode_on


modmap("refresh", {}, when=refresh)
modmap("gui roles", {Key.RIGHT_SHIFT: Key.RIGHT_CTRL, Key.CAPSLOCK: Key.LEFT_META},
       when=lambda ctx: prefs.focused and not ctx_app_is_terminal and not ctx_app_is_remote)
modmap("term roles", {Key.RIGHT_SHIFT: Key.RIGHT_CTRL}, when=lambda ctx: ctx_app_is_terminal)
multipurpose_modmap("tab", {Key.TAB: [Key.TAB, Key.RIGHT_CTRL]},
                    when=lambda ctx: not ctx_app_is_remote)

keymap("editor", {
    C("RC-t"): C("C-Shift-t"),
    C("RC-Shift-n"): [C("C-n"), sleep(0.25), C("Enter")],
    C("Super-j"): str_to_keystrokes("Hi!"),
    C("RC-u"): unicode_addr_to_keystrokes(0x00e9),
    C("RC-i"): None,
    C("RC-Tab"): [bind, C("Alt-Tab")],
    C("RC-m"): toggle,
    C("RC-e"): swallow,
}, when=matchProps(clas="^exampleeditor$", name="^Main$"))
keymap("after toggle", {C("RC-k"): C("C-k")}, when=lambda ctx: mode_on)
keymap("terminal", {C("RC-c"): C("C-Shift-c"), C("LC-c"): C("C-c")},
       when=lambda ctx: ctx_app_is_terminal)
keymap("taps", {C("RC-Shift-x"): MultiTap(C("C-x"), C("C-y"))},
       when=lambda ctx: not ctx_app_is_remote)
if DESKTOP_ENV == "exampledesk":
    keymap("desk", {C("RC-q"): C("Alt-F4")})
keymap("remote", {C("RC-v"): C("C-v")}, when=lambda ctx: ctx_app_is_remote)
setup_level3_combos_via_left_alt(when=lambda ctx: ctx_ovl_extras and not ctx_app_is_terminal)
timeouts(multipurpose=1)
'''

HEADER = "".join(f"#define KEY_{n.replace('_', '') if not n.startswith('KEY_') else n[4:]} {c}\n"
                 for n, c in KEYS.items()) + "#define KEY_FN 0x1d0\n"


def write(root, outside, config=CONFIG_PY):
    """Writes the fixture tree under `root`; returns (config, header)."""
    files = {
        "km/__init__.py": "", "km/models/__init__.py": "",
        "km/models/key.py": KEY_PY, "km/models/modifier.py": MODIFIER_PY, "km/api.py": API_PY,
        "helpers/__init__.py": "", "helpers/prefs.py": PREFS_PY, "helpers/envinfo.py": ENV_PY,
        "config.py": config.replace("OUTSIDE", repr(outside)),
        "header.h": HEADER,
    }
    for rel, text in files.items():
        path = os.path.join(root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)
    return os.path.join(root, "config.py"), os.path.join(root, "header.h")


def listing(root):
    out = []
    for d, dirs, files in os.walk(root):
        for f in files:
            p = os.path.join(d, f)
            out.append((os.path.relpath(p, root), os.path.getsize(p)))
    return sorted(out)
