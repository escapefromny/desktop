"""What a `cabbie test` report's `output:` line should say for an action.

The inventory gives each row's Linux output as an action. This module plays
that action the way keys.md (Output, Actions) and docs/cabbie-test.md
describe it, producing output key events, and then writes them as the
report's tokens:

- every non-modifier key press is a chord of the modifiers down at that
  moment (`Ctrl-W`), modifiers in the order Ctrl Alt Shift Super AltGr;
- a modifier key pressed and released with nothing in between is its name
  (`LEFTMETA`);
- pauses and effects are `sleep(200)`, `notify("…")`, `builtin(name)`.

An action's chords set the output modifiers to exactly what they name, so
nothing of the input combo leaks; only raw keys (gaps.md G3), which go out
the moment they are pressed, are down before the action starts and come
back to rest after it.
"""

OUT_MOD_KEY = {
    "Ctrl": "LEFTCTRL",
    "Alt": "LEFTALT",
    "Shift": "LEFTSHIFT",
    "Super": "LEFTMETA",
    "AltGr": "RIGHTALT",
}
MOD_ORDER = ["Ctrl", "Alt", "Shift", "Super", "AltGr"]
MODIFIER_KEYS = ["LEFTCTRL", "RIGHTCTRL", "LEFTALT", "RIGHTALT", "LEFTSHIFT", "RIGHTSHIFT", "LEFTMETA", "RIGHTMETA"]
KEY_MOD = {
    "LEFTCTRL": "Ctrl",
    "RIGHTCTRL": "Ctrl",
    "LEFTALT": "Alt",
    "RIGHTALT": "AltGr",
    "LEFTSHIFT": "Shift",
    "RIGHTSHIFT": "Shift",
    "LEFTMETA": "Super",
    "RIGHTMETA": "Super",
}

_SHIFTED = dict(zip('_+{}|:"~<>?!@#$%^&*()', ["MINUS", "EQUAL", "LEFTBRACE", "RIGHTBRACE", "BACKSLASH",
    "SEMICOLON", "APOSTROPHE", "GRAVE", "COMMA", "DOT", "SLASH", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]))
_PLAIN = dict(zip("-=[]\\;'`,./ ", ["MINUS", "EQUAL", "LEFTBRACE", "RIGHTBRACE", "BACKSLASH", "SEMICOLON",
    "APOSTROPHE", "GRAVE", "COMMA", "DOT", "SLASH", "SPACE"]))


def us_keystroke(c):
    """(shift, key) for a character on a US layout."""
    if c.isascii() and c.isalpha():
        return (c.isupper(), c.upper())
    if c.isascii() and c.isdigit():
        return (False, c)
    if c in _PLAIN:
        return (False, _PLAIN[c])
    if c in _SHIFTED:
        return (True, _SHIFTED[c])
    if c == "\n":
        return (False, "ENTER")
    return us_keystroke("?")


def key_name(name):
    """An inventory key name (`PageUp`, `Esc`) as the kernel writes it."""
    return name.upper()


class Player:
    """Plays actions into output key events."""

    def __init__(self, state, raw=(), launcher=("Ctrl", "Shift"), launcher_key="SPACE"):
        self.state = dict(state)
        self.written = set()  # state variables the action wrote
        self.raw = [OUT_MOD_KEY[m] for m in raw]
        self.events = []
        self.down = set()
        self.launcher = (tuple(launcher), launcher_key)
        for k in self.raw:
            self.put(k, True)

    def put(self, key, press):
        self.down.discard(key) if not press else self.down.add(key)
        self.events.append(("key", key, press))

    def set_mods(self, target):
        for k in MODIFIER_KEYS:
            if k in self.down and k not in target:
                self.put(k, False)
        for k in MODIFIER_KEYS:
            if k not in self.down and k in target:
                self.put(k, True)

    def settle(self):
        for k in MODIFIER_KEYS:
            if k in self.down and k not in self.raw:
                self.put(k, False)

    def tap(self, mods, key):
        self.set_mods({OUT_MOD_KEY[m] for m in mods})
        if key in self.down:
            self.put(key, False)
        self.put(key, True)
        self.put(key, False)

    def unicode(self, text):
        for c in text:
            self.tap(("Ctrl", "Shift"), "U")
            for d in format(ord(c), "x"):
                self.tap((), d.upper())
            self.tap((), "SPACE")

    def text(self, text):
        for c in text:
            shift, key = us_keystroke(c)
            self.tap(("Shift",) if shift else (), key)

    def run(self, a, taps=1):
        kind = a[0]
        if kind == "chord":
            self.tap(a[1], key_name(a[2]))
        elif kind == "bind":
            self.run(a[1])
        elif kind == "seq":
            for x in a[1]:
                self.run(x)
        elif kind == "sleep":
            self.settle()
            self.events.append(("tok", f"sleep({a[1]})"))
        elif kind == "text":
            self.text(a[1])
        elif kind == "unicode":
            self.unicode(a[1])
        elif kind == "unicode_state":
            self.unicode(str(self.state[a[1]]))
        elif kind == "ignore":
            pass
        elif kind == "set":
            self.state[a[1]] = a[2]
            self.written.add(a[1])
        elif kind == "latch":
            was = self.state[a[1]] is True
            self.run(a[2] if was else a[3])
            if a[4] == "toggle":
                self.state[a[1]] = not was
                self.written.add(a[1])
        elif kind == "multitap":
            items = a[1]
            self.run(items[min(max(taps, 1), len(items)) - 1])
        elif kind == "launcher":
            self.tap(*self.launcher)
        elif kind == "builtin":
            self.events.append(("tok", f"builtin({a[1]})"))
        elif kind == "log":
            self.events.append(("tok", "builtin(log_context)"))
        elif kind == "notify":
            self.events.append(("tok", "notify"))
        else:
            raise ValueError(f"cannot play {a!r}")

    def finish(self):
        """Settles after the action, then lets go of the raw keys."""
        self.settle()
        for k in self.raw:
            if k in self.down:
                self.put(k, False)


def tokens(events, notify_text=""):
    """The report's `output:` tokens for `events`."""
    down = []  # [key, alone]
    out = []

    def mods(except_key=None):
        ms = {KEY_MOD[k] for k, _ in down if k != except_key}
        return [m for m in MOD_ORDER if m in ms]

    for e in events:
        if e[0] == "tok":
            out.append(f'notify("{notify_text}")' if e[1] == "notify" else e[1])
            continue
        _, key, press = e
        if key in KEY_MOD:
            if press:
                down.append([key, True])
            else:
                for i, (k, alone) in enumerate(down):
                    if k == key:
                        del down[i]
                        if alone:
                            out.append("-".join(mods() + [key]))
                        break
        elif press:
            for d in down:
                d[1] = False
            out.append("-".join(mods() + [key]))
    return out


def play(action, state, raw=(), taps=1, notify_text=""):
    """(tokens, final state) for `action` with `raw` output modifiers held
    as raw keys."""
    toks, after, _ = play_writes(action, state, raw, taps, notify_text)
    return toks, after


def play_writes(action, state, raw=(), taps=1, notify_text=""):
    """`play`, plus the names of the state variables the action wrote, even
    those it wrote back to the value they had."""
    p = Player(state, raw)
    p.run(action, taps)
    p.finish()
    return tokens(p.events, notify_text), p.state, p.written


def defaults(mods, key):
    """A combo going out through the role defaults: its default output
    modifiers, then the key."""
    return ["-".join([m for m in MOD_ORDER if m in mods] + [key_name(key)])]
