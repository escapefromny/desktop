"""The inventory's output notation (README.md, Output notation), parsed.

An action is one of:

- ("chord", mods, key): `Ctrl-Shift-T`, or a bare key `Esc` (no mods)
- ("seq", [actions])
- ("bind", chord)
- ("sleep", ms)
- ("text", str) and ("context_report",) for `text(<context report>)`
- ("unicode", str) where str holds the characters, or ("unicode_state", name)
- ("ignore",), ("launcher",)
- ("set", name, value) with value a bool or a str (characters)
- ("latch", name, on, off, then)
- ("multitap", [actions])
- ("builtin", name), ("notify", placeholder), ("log",)

Modmap targets (roles.md, modmaps.md): ("key", key), ("role", role),
("raw", key), ("multipurpose", tap, hold).
"""

import re

OUTPUT_MODS = ["Ctrl", "Alt", "Shift", "Super", "AltGr"]


class NotationError(Exception):
    pass


TOKEN_RE = re.compile(
    r"""\s*(?:
      (?P<str>"(?:[^"\\]|\\.)*")
    | (?P<ph><[^>]*>)
    | (?P<punct>[\[\](),=])
    | (?P<word>[^\s\[\](),="<>]+)
    )""",
    re.X,
)


def tokens(text):
    pos = 0
    out = []
    while pos < len(text):
        if text[pos:].strip() == "":
            break
        m = TOKEN_RE.match(text, pos)
        if not m or m.end() == pos:
            raise NotationError(f"cannot read `{text}` at {pos}")
        kind = m.lastgroup
        out.append((kind, m.group(kind)))
        pos = m.end()
    return out


def code_points(word):
    """`U+00E9` as its character."""
    m = re.fullmatch(r"U\+([0-9A-F]{4,6})", word)
    if not m:
        raise NotationError(f"`{word}` is not a code point")
    return chr(int(m.group(1), 16))


def chord(word):
    parts = word.split("-")
    key = parts[-1]
    mods = parts[:-1]
    for m in mods:
        if m not in OUTPUT_MODS:
            raise NotationError(f"`{m}` in `{word}` is not an output modifier")
    if not key:
        raise NotationError(f"`{word}` has no key")
    return ("chord", tuple(mods), key)


class Parser:
    def __init__(self, text):
        self.text = text
        self.toks = tokens(text)
        self.i = 0

    def peek(self):
        return self.toks[self.i] if self.i < len(self.toks) else (None, None)

    def next(self):
        t = self.peek()
        if t[0] is None:
            raise NotationError(f"`{self.text}` ends early")
        self.i += 1
        return t

    def expect(self, value):
        kind, v = self.next()
        if v != value:
            raise NotationError(f"`{self.text}`: expected `{value}`, found `{v}`")

    def done(self):
        if self.i != len(self.toks):
            raise NotationError(f"`{self.text}`: unexpected `{self.peek()[1]}`")

    def args(self):
        """Comma-separated arguments up to `)`, each an action or a
        `name=value` pair (returned as ("kw", name, raw token))."""
        self.expect("(")
        out = []
        while True:
            kind, v = self.peek()
            if v == ")":
                self.next()
                return out
            if kind == "word" and self.i + 1 < len(self.toks) and self.toks[self.i + 1][1] == "=":
                self.next()
                self.next()
                k2, v2 = self.peek()
                if k2 == "str" or v2 in ("true", "false", "toggle", "keep"):
                    self.next()
                    out.append(("kw", v, (k2, v2)))
                else:
                    out.append(("kw", v, self.action()))
            else:
                out.append(self.action_or_atom())
            if self.peek()[1] == ",":
                self.next()

    def action_or_atom(self):
        kind, v = self.peek()
        if kind in ("str", "ph"):
            self.next()
            return (kind, v)
        return self.action()

    def action(self):
        kind, v = self.next()
        if v == "[":
            items = []
            while self.peek()[1] != "]":
                items.append(self.action())
                if self.peek()[1] == ",":
                    self.next()
            self.next()
            return ("seq", items)
        if kind != "word":
            raise NotationError(f"`{self.text}`: unexpected `{v}`")
        if self.peek()[1] != "(":
            if v == "ignore":
                return ("ignore",)
            if v == "launcher":
                return ("launcher",)
            return chord(v)
        args = self.args()
        return call(v, args, self.text)


def kw(args, name, text):
    for a in args:
        if a[0] == "kw" and a[1] == name:
            return a[2]
    raise NotationError(f"`{text}`: missing `{name}=`")


def set_value(tok, text):
    kind, v = tok
    if kind == "word" and v in ("true", "false"):
        return v == "true"
    if kind == "str":
        s = v[1:-1]
        return code_points(s) if s else ""
    raise NotationError(f"`{text}`: bad set value `{v}`")


def call(name, args, text):
    if name == "bind":
        (c,) = args
        if c[0] != "chord":
            raise NotationError(f"`{text}`: bind takes a chord")
        return ("bind", c)
    if name == "sleep":
        (a,) = args
        return ("sleep", int(a[2]))
    if name == "text":
        (a,) = args
        if a[0] == "ph":
            return ("context_report",)
        return ("text", a[1][1:-1])
    if name == "unicode":
        (a,) = args
        word = a[2]
        if word.startswith("$"):
            return ("unicode_state", word[1:])
        return ("unicode", code_points(word))
    if name == "set":
        (a,) = args
        if a[0] != "kw":
            raise NotationError(f"`{text}`: set takes name=value")
        return ("set", a[1], set_value(a[2], text))
    if name == "latch":
        var = args[0][2]
        on, off = kw(args, "on", text), kw(args, "off", text)
        then = kw(args, "then", text)[1]
        return ("latch", var, on, off, then)
    if name == "multitap":
        return ("multitap", list(args))
    if name == "builtin":
        return ("builtin", args[0][2])
    if name == "notify":
        return ("notify", args[0][2])
    if name == "log":
        return ("log",)
    raise NotationError(f"`{text}`: unknown form `{name}(`")


def parse(text):
    p = Parser(text)
    a = p.action()
    p.done()
    return a


def parse_target(text):
    """A modmap target: key(X), role(R), raw(K), multipurpose(tap=, hold=)."""
    m = re.fullmatch(r"(key|role|raw)\((\w+)\)", text)
    if m:
        return (m.group(1), m.group(2))
    m = re.fullmatch(r"multipurpose\(tap=(\w+), hold=(.+)\)", text)
    if m:
        return ("multipurpose", m.group(1), parse_target(m.group(2)))
    raise NotationError(f"`{text}` is not a modmap target")
