"""Reading `cabbie test` reports (format `cabbie-test 1`, docs/cabbie-test.md)."""

from dataclasses import dataclass, field

HEADER = "cabbie-test 1"


class ReportError(ValueError):
    """A report that does not follow the format."""


@dataclass
class Decision:
    kind: str          # modmap, keymap, multitap or defaults
    origin: str = ""   # path:line:column, empty for defaults
    name: str = ""     # the keymap or modmap name
    text: str = ""     # everything after the kind and `: `

    @property
    def action(self):
        """For keymap and multitap decisions: the action, in config syntax."""
        if self.kind not in ("keymap", "multitap"):
            return ""
        _, sep, action = self.text.partition(" = ")
        return action if sep else ""


@dataclass
class StepResult:
    step: str
    decisions: list = field(default_factory=list)
    output: list = field(default_factory=list)
    events: list = field(default_factory=list)
    stuck: list = field(default_factory=list)


@dataclass
class Report:
    context: str
    kbtype: str
    steps: list
    state: dict


def split_list(text):
    """Splits a `, `-separated token list, keeping commas inside brackets,
    parentheses and quoted strings (`exec(["a", "b"])`, `notify("x, y")`)."""
    if text == "none":
        return []
    items, depth, quote, start, i = [], 0, False, 0, 0
    while i < len(text):
        ch = text[i]
        if quote:
            if ch == "\\":
                i += 1
            elif ch == '"':
                quote = False
        elif ch == '"':
            quote = True
        elif ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        elif ch == "," and depth == 0 and text.startswith(", ", i):
            items.append(text[start:i])
            start = i + 2
            i += 1
        i += 1
    if quote or depth != 0:
        raise ReportError(f"unbalanced token list: {text!r}")
    items.append(text[start:])
    if any(not s for s in items):
        raise ReportError(f"empty token in list: {text!r}")
    return items


def _decision(kind, rest):
    if kind == "defaults":
        return Decision(kind, text=rest)
    # `<origin> "<name>": <text>`; the name is a quoted, escaped string.
    origin, sep, tail = rest.partition(' "')
    if not sep:
        raise ReportError(f"{kind} line without a name: {rest!r}")
    i, name = 0, []
    while i < len(tail):
        ch = tail[i]
        if ch == "\\" and i + 1 < len(tail):
            name.append(tail[i + 1])
            i += 2
            continue
        if ch == '"':
            break
        name.append(ch)
        i += 1
    else:
        raise ReportError(f"unterminated name in: {rest!r}")
    after = tail[i + 1:]
    if not after.startswith(": "):
        raise ReportError(f"missing ': ' after the name in: {rest!r}")
    return Decision(kind, origin, "".join(name), after[2:])


def parse(text):
    """Parses one report. Raises ReportError."""
    lines = text.splitlines()
    if not lines or lines[0] != HEADER:
        first = lines[0] if lines else ""
        raise ReportError(f"not a {HEADER!r} report (first line {first!r})")
    fields = {}
    steps, state = [], {}
    for n, line in enumerate(lines[1:], start=2):
        if line.startswith("  "):
            if not steps:
                raise ReportError(f"line {n}: indented line before any step")
            key, sep, rest = line[2:].partition(": ")
            if not sep:
                raise ReportError(f"line {n}: no ': ' in {line!r}")
            step = steps[-1]
            if key in ("modmap", "keymap", "multitap", "defaults"):
                step.decisions.append(_decision(key, rest))
            elif key == "output":
                step.output = split_list(rest)
            elif key == "events":
                step.events = split_list(rest)
            elif key == "stuck":
                step.stuck = split_list(rest)
            else:
                raise ReportError(f"line {n}: unknown step line {key!r}")
            continue
        key, sep, rest = line.partition(": ")
        if not sep:
            raise ReportError(f"line {n}: no ': ' in {line!r}")
        if key in ("context", "kbtype"):
            if steps or key in fields:
                raise ReportError(f"line {n}: {key} out of place")
            fields[key] = rest
        elif key == "step":
            steps.append(StepResult(rest))
        elif key == "state":
            name, eq, value = rest.partition(" = ")
            if not eq:
                raise ReportError(f"line {n}: malformed state line")
            state[name] = value
        else:
            raise ReportError(f"line {n}: unknown line {key!r}")
    for key in ("context", "kbtype"):
        if key not in fields:
            raise ReportError(f"missing {key} line")
    return Report(fields["context"], fields["kbtype"], steps, state)


def touches_state(step):
    """Whether a step's keymap decision changes declared state, so that a
    later step in the same run no longer starts from the defaults."""
    for d in step.decisions:
        action = d.action
        if "set = " in action or "latch = " in action:
            return True
    return False


def is_bind(step):
    return any("bind = " in d.action for d in step.decisions)
