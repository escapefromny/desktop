"""Reads the behavior inventory (escapefromny docs/specs/keys-inventory).

The inventory's layout is defined in its README.md: every table sits in a
section headed `### <title>`, followed by `Section:`, `Context:` and `Test:`
lines and a four-column table. groups.md lists the groups. This module turns
those into plain data and checks the layout as it goes, so a malformed file
fails loudly instead of producing fewer tests.
"""

import re
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

SECTION_RE = re.compile(
    r"^Section: `(?P<id>[^`]+)` · Slot: `(?P<slot>[^`]+)` · position (?P<pos>\d+)$"
)
ROW_RE = re.compile(r"^\| `(?P<combo>[^`]+)` \| `(?P<out>.+?)` \|(?P<effect>[^|]*)\|(?P<why>.*)\|$")

SEPARATOR_RE = re.compile(r"^\|(?:\s*:?-+:?\s*\|)+$")

# Inventory files that hold no rule tables.
PROSE_FILES = {"README.md", "gaps.md", "lessons.md", "deadkeys.md", "enter-to-rename.md", "settings.md", "groups.md"}


class InventoryError(Exception):
    pass


@dataclass
class Row:
    combo: str
    output: str
    effect: str
    why: str


@dataclass
class Section:
    file: str
    title: str
    id: str
    slot: str
    position: int
    context: dict
    tests: list
    rows: list = field(default_factory=list)
    prose: list = field(default_factory=list)


def inline_table(text, where):
    """Parses a TOML inline table (or an array of them) as written in a
    `Context:` or `Test:` line."""
    try:
        return tomllib.loads(f"v = {text}")["v"]
    except tomllib.TOMLDecodeError as e:
        raise InventoryError(f"{where}: not a TOML value: {text}: {e}") from e


def backticked(line, prefix, where):
    m = re.fullmatch(prefix + r": `(.*)`", line)
    if not m:
        raise InventoryError(f"{where}: expected `{prefix}: `...``, found {line!r}")
    return m.group(1)


def read_file(path):
    """The sections of one inventory file, in file order."""
    lines = path.read_text(encoding="utf-8").splitlines()
    sections = []
    i = 0
    while i < len(lines):
        line = lines[i]
        if not line.startswith("### "):
            i += 1
            continue
        where = f"{path.name}:{i + 1}"
        title = line[4:].strip()
        header = [l for l in lines[i + 1 : i + 8] if l.strip()]
        m = SECTION_RE.match(header[0]) if header else None
        if not m:
            raise InventoryError(f"{where}: section `{title}` has no Section line")
        context = inline_table(backticked(header[1], "Context", where), where)
        tests = inline_table(backticked(header[2], "Test", where), where)
        if isinstance(tests, dict):
            tests = [tests]
        sec = Section(
            file=path.name,
            title=title,
            id=m["id"],
            slot=m["slot"],
            position=int(m["pos"]),
            context=context,
            tests=tests,
        )
        i += 1
        # Skip the three header lines, then read prose and the table until
        # the next section.
        seen = 0
        while i < len(lines) and seen < 3:
            if lines[i].strip():
                seen += 1
            i += 1
        while i < len(lines) and not lines[i].startswith("#"):
            l = lines[i]
            if l.startswith("|"):
                # Every table line is the separator, the header (the line
                # just above the separator) or a row.
                below = lines[i + 1] if i + 1 < len(lines) else ""
                if not SEPARATOR_RE.match(l) and not SEPARATOR_RE.match(below):
                    r = ROW_RE.match(l)
                    if not r:
                        raise InventoryError(f"{path.name}:{i + 1}: malformed row {l!r}")
                    sec.rows.append(Row(r["combo"], r["out"], r["effect"].strip(), r["why"].strip()))
            elif not l.strip():
                pass
            else:
                sec.prose.append(l.strip())
            i += 1
        if not sec.rows:
            raise InventoryError(f"{where}: section `{sec.id}` has no rows")
        sections.append(sec)
    return sections


def read_inventory(root):
    """Every section of every table file under `root`, keyed by file name.
    Fails on duplicate section ids or (slot, position) pairs."""
    root = Path(root)
    files = sorted(p for p in root.glob("*.md") if p.name not in PROSE_FILES)
    if not files:
        raise InventoryError(f"{root}: no inventory files")
    by_file = {}
    ids = {}
    slots = {}
    for p in files:
        secs = read_file(p)
        if not secs:
            raise InventoryError(f"{p.name}: no sections")
        for s in secs:
            if s.id in ids:
                raise InventoryError(f"section `{s.id}` in {p.name} and {ids[s.id]}")
            ids[s.id] = p.name
            key = (s.slot, s.position)
            if key in slots:
                raise InventoryError(f"{s.slot} position {s.position}: `{s.id}` and `{slots[key]}`")
            slots[key] = s.id
        by_file[p.name] = secs
    return by_file


GROUP_HEAD_RE = re.compile(r"^## `(?P<name>[^`]+)`$")
COUNT_RE = re.compile(r"(\d+) rules?\.")


def read_groups(root):
    """groups.md as {name: {"kind": "app"|"title", "rules": [...]}}. A rule
    is a pattern string, or a dict of app/not_app/title/not_title. Checks
    each group's stated rule count."""
    path = Path(root) / "groups.md"
    lines = path.read_text(encoding="utf-8").splitlines()
    groups = {}
    name = None
    count = None
    for n, line in enumerate(lines, 1):
        m = GROUP_HEAD_RE.match(line)
        if m:
            name = m["name"]
            count = None
            groups[name] = {"kind": "app", "rules": []}
            continue
        if name is None:
            continue
        c = COUNT_RE.search(line)
        if c and count is None and not line.startswith("|") and not line.startswith("`"):
            count = int(c.group(1))
            groups[name]["count"] = count
            if "Title-only group" in line:
                groups[name]["kind"] = "title"
        if line.startswith("`"):
            groups[name]["rules"].extend(re.findall(r"`([^`]+)`", line))
        elif line.startswith("| ") and not line.startswith("| app") and not line.startswith("|---"):
            cells = [c.strip() for c in line.strip().strip("|").split(" | ")]
            if len(cells) != 4:
                raise InventoryError(f"groups.md:{n}: expected four cells: {line!r}")
            rule = {}
            for key, cell in zip(("app", "not_app", "title", "not_title"), cells):
                if cell:
                    rule[key] = cell.strip("`").replace("\\|", "|")
            groups[name]["rules"].append(rule)
    for g, d in groups.items():
        if d.get("count") != len(d["rules"]):
            raise InventoryError(f"groups.md: `{g}` says {d.get('count')} rules, lists {len(d['rules'])}")
    return groups
