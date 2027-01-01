# The dock's protocol

How `efny-dock` (this crate, "the program") and its host in the GNOME Shell
extension (`extension/src/dock/`, "the host") talk. The host starts
the program as a private Wayland client and owns its stdin and stdout:

- host to program: the program's stdin;
- program to host: the program's stdout. stderr is the program's log and
  carries no messages.

The protocol version is **4**. Both ends carry it as a constant (Rust
`protocol::VERSION`, TypeScript `PROTOCOL_VERSION` in `protocol.ts`), and
`protocol-fixtures.jsonl` beside this file carries it in its header; each
end's tests compare its constant with the header, so neither can change
alone. Any change to a message, a field or its meaning bumps it. Both ends
ship together, so there is no negotiation: the versions are equal or the
host gives up on the program.

This file and [PROTOCOL-SETTINGS.md](PROTOCOL-SETTINGS.md) (which settings
each end follows) are the protocol's one description.

The codecs: Rust `src/protocol/`, TypeScript
`extension/src/dock/protocol*.ts`. Both decode every input to a
message or a rejection and never panic or throw; both encode by building the
line and decoding it again, so neither ever writes a line the other would
reject.

## Lines

One JSON object per line, UTF-8, ended by `\n` (writers never write `\r`;
readers take a `\r` before the `\n` as JSON whitespace). A line is at most
**4194304** bytes without its `\n`, and nested at most **16** deep (the
message object is 1). The message's kind is its string field `type`; its
other fields sit beside it.

A reader checks, in this order, and the first failure is the line's
rejection class:

| Class | The line |
|---|---|
| `too-long` | is longer than the cap. The reader drops it to its `\n` without holding it. |
| `not-utf8` | is not valid UTF-8 (overlong forms and encoded surrogates included). |
| `too-deep` | nests `[`/`{` (outside strings) deeper than 16, counted before parsing, balanced or not. |
| `bad-json` | is not one JSON value (empty, trailing text, a BOM, comments, `NaN`), or holds what one end could not carry the same way: a lone surrogate escape (`"\ud800"`), or a number beyond the double range (`1e400`), wherever they are. |
| `not-object` | is JSON but not an object. |
| `no-type` | has no `type`, or a `type` that is not a string. |
| `unknown-type` | has a `type` this direction does not have. |
| `bad-field` | is a known message with a field missing, of the wrong type or out of range; the error names the field's path, as `tiles[2].face.layers[0].size`. Fields are checked in the order listed below. |

Further rules both ends follow:

- **Fields.** Every listed field is required. A nullable one must be there,
  as `null`. Fields a reader does not know are ignored, and dropped if it
  re-encodes the message. A repeated key: the last one wins.
- **Numbers.** JSON has one number type: an integer field takes any whole
  number however written (`7`, `7.0`, `70E-1`, `-0`). Integers are 0 to
  4294967295 unless said otherwise. Other numbers are finite doubles.
- **Strings** may be empty unless said otherwise; a *key* is a string that
  is not empty. Any Unicode is allowed, `\u0000` included.
- **The end of the stream.** A last line without its `\n` is incomplete and
  dropped.

What a reader does with a rejected line: drops it, logs the first rejection
of each class (class, path, at most 64 bytes of an unknown `type`, and at
most 200 bytes of the line) and counts the rest, and carries on. A rejected line never ends the connection, with
two exceptions: the first line (see the handshake), and a host that has
rejected **100** lines from one program, which kills it as misbehaving (that
counts as a death, below). A valid message that comes at the wrong time is
ignored the same way (logged once per type).

**A flooding program.** After the handshake the host takes at most **100**
lines a second (valid or not, `pong` included) and drops the rest of that
second's undecoded, logged once: a burst loses messages, a `pong` among them.
Of those that make the shell act (`click`, `drop-files`, `command`,
`open-item`, `show-folder`, `show-apps`, `arrange`, `remove`) it carries out **20** a second, the
same way. More than 100 lines, 20 of those, or **8388608** bytes of anything
(before the handshake too) a second, in **2** seconds in a row, is a flood,
killed as a death. A second is counted from the first arrival after the
last one ended, so a program that floods from its start dies just after
1 s. The host reads below the shell's redraws, at most every 4 ms: a
faster writer is held back by the full pipe, never the shell.

## Handshake

Each end's first line is `hello`, written at once, without waiting for the
other's:

    {"type":"hello","version":4}

`hello` never changes shape, so ends of different versions read each
other's. The program writes its `hello` before anything slow (before opening
a display), and must read the host's `hello` as its first line.

- **The host** waits up to **10 s** for the program's first line, writing
  nothing after its own `hello` meanwhile (it queues no state until then).
  A `hello` of version 4: it sends the whole state. A `hello` of another
  version, any other first line, or no line in 10 s: the program does not
  speak this protocol. The host logs that once (with both versions when it
  has them), kills the program and gives up: no restart, and no dock until
  `dock-enabled` is turned off and on or the next login. An upgraded binary beside an extension that
  has not been reloaded lands here, by design.
- **The program**, if the host's first line is not `hello` of version 4,
  writes one line on stderr saying what it got and exits with status **3**
  without opening any window. The host, seeing status 3, gives up as for a
  mismatch. Before the host's `hello`, the program sends nothing but its own.

## The whole state, and restarts

After the handshake, the host sends `config`, `screen`, `tiles`, then a
`stack` for every stack tile, in that order. The program shows nothing until
it has `config`, `screen` and `tiles`. A program that dies is restarted
(250 ms later in the spike; the "keeps dying" limit is the host's) and
the new one gets a new handshake and the whole state again: the host keeps
nothing per process (no pending menu, no open stack, no gap), and the new
program starts with nothing open.

## Host to program

| `type` | Fields | Kind |
|---|---|---|
| `hello` | `version` integer | first line |
| `config` | `iconSize` integer, 16 to 128; `magnification` integer, 0 (none) or 16 to 128; `showIndicators` bool; `animateOpening` bool | state |
| `screen` | `width`, `height`, `scale` numbers > 0; `work` [x, y, width, height], numbers, width and height >= 0 | state |
| `tiles` | `tiles` [Tile], in dock order; the program shows at most the first **500** and drops the rest (logged) | state |
| `stack` | `view` `fan`, `grid` or `list` (`list` opens as a grid for now); `display` `folder` or `stack`; `page` Page | state per `page.key` |
| `subfolder` | `page` Page: the folder an open grid went into | answer to `enter-folder` |
| `menu` | `key` key; `entries` [MenuEntry] | answer to `ask-menu` |
| `gap` | `place` integer or null: make room before that tile for a drag, or close the room | state |
| `close` | (none): close any menu or stack at once | state |
| `launched` | `key` key: the host launched that tile's app | event |
| `ping` | `id` integer | liveness |

**Tile**, by its `kind`, checked first, then `key` (a key) for every kind:

- `app`: `key`, `name` string, `icon` string (a file path, empty for
  none), `state` `stopped`, `starting` or `running`, `normalize` bool (draw
  the icon normalized), `files` bool (takes dropped files), `drag` Drag. Apps, the Trash
  (`trash`) and Show Apps (`show-apps`) are all `app` tiles.
- `separator`: `key`.
- `stack`: `key`, `name` string, `face` Face, `drag` Drag.

**Drag** says what dragging the tile with the left button does; the program
lets nothing else be dragged, and opens room only where a drop would count:

- `none`: nothing; it stays.
- `pinned`: it moves among the `pinned` tiles; off the dock, it is removed.
- `pin`: among the `pinned` tiles, it is pinned there; elsewhere it goes back.
- `stack`: it moves among the `stack` tiles; off the dock, it is removed.
- `remove`: it has its place; off the dock, it is removed.

**Face**, by `kind`: `icon`: `icon` string, `glyph` Layer or null, `dimmed`
bool; `pile`: `layers` [Layer], `dimmed` bool. **Layer**: `icon` string,
`x`, `y` numbers, `size` number >= 0, `rotation` number (degrees), in a
square of side 1000. The program draws at most a pile's last **16** layers,
and in one `tiles`, in order, at most **128** layers behind the front ones (a
glyph counts as one, its folder as the front): past that, only the front.
These bounds count pictures, not time: a host that sends 500 tiles of
large pictures at scale 8 can keep the reader past the pong deadline.

**Page**: `key` key (the stack's tile), `title` string, `uri` string or null
(null for Applications), `kind` `folder` or `applications`, `usable` bool,
`note` string or null (shown instead of items: "Loading…", "Empty", why it
cannot be read), `total` integer, at least the number of `items`, `items`
[Item]. **Item**: `id` key (an app id or a file URI), `label` string, `icon`
string, `does` `open`, `folder` or `nothing`, `fit` bool. A page longer than
the line cap is the host's to trim (fewer `items`, same `total`).

**MenuEntry**, by `kind`: `item`: `label` string, `command` an object with a
string `kind`, `checked` bool, `sensitive` bool; `separator`; `title`:
`label`; `submenu`: `label`, `items` [MenuEntry] (opens beside its row). The
`command` is the host's own (`menu-model`'s `MenuCommand`); the program only
sends it back. It shows at most a menu's first **500** entries, counted in
order with those inside submenus.

The program: takes the latest of each state message as the truth; keeps a
`stack` page until a `tiles` without its key arrives (a page may come before
the tiles that name it; of the pages for keys no tile has, it keeps the
latest, and before it only as many as fit in 64 pages and 64 MiB of
pictures and text); opens a `menu` only if it is for the key it last
asked about and nothing has been opened or closed since, else ignores it;
shows a `subfolder` only if the grid it was asked for is still open; on a
`screen` that differs from the last, closes what is open. With
`animateOpening` false, neither `launched` nor `starting` bounces.

## Program to host

| `type` | Fields | When |
|---|---|---|
| `hello` | `version` integer | first line |
| `click` | `key` | a tile was clicked |
| `drop-files` | `key`; `files` [string] (paths) | files dropped on a tile with `files` true |
| `ask-menu` | `key` | a tile was right-clicked |
| `command` | `key`; `command` object with a string `kind` | a menu item was picked |
| `open-item` | `key` (the stack); `id` key | an item with `does` `open` |
| `enter-folder` | `key`; `uri` key; `title` string | a grid went into an item with `does` `folder` |
| `show-folder` | `uri` key | show a folder in Files (the fan's folder items, a page's control) |
| `show-apps` | (none) | the Applications page's control |
| `arrange` | `key`; `before` key or null | a tile was dragged to before that one, or after the last of those it goes among |
| `remove` | `key` | a tile was dragged off the dock |
| `shape` | `x`, `y`, `width` numbers ≥ 0; `height` number > 0 | the dock's background is there now, in its window: first when it is drawn, then whenever it is another, at most every 16 ms. The host blurs the wallpaper behind it |
| `pong` | `id` integer | answer to `ping` |

The host checks each against what it has now: a key that is no longer a
tile, an item it did not send in that stack's last page, or a `command` that
is not one of the entries of the last `menu` it sent for that key is
ignored (logged once). So is an `arrange` or `remove` the tiles' `drag` does
not allow. The program shows a drop's result at once, before the host's
`tiles` say so: a host that changes nothing for one it carried out sends
`tiles` again. Everything may arrive while a menu or stack is open,
and after the host has sent `close`.

## Queues and back-pressure

Pipes hold 64 KiB (measured below). Neither end may block on the other or
grow without bound:

- **Host writes** go through a coalescing queue (`protocol-queue.ts`), one
  line in flight at a time. The pipe is non-blocking (`pipe-writer.ts`):
  each write offers it at most 64 KiB, at once and then whenever it has
  room, so the shell's main loop never waits. Each message has a slot: its
  `type`, or `stack:<page.key>` and `launched:<key>`. A message replaces the
  queued one in its slot and moves to the back, so the queue holds at most
  one message per slot, and the program gets the latest of each, in the
  order they were last changed. `hello` is written first, outside the
  queue; the host takes from the queue only once the program's `hello`
  matched. The queue is capped at **16 MiB** of lines; a push past that means
  the program has not read for a long time, so the host kills it (a death).
  Encoding happens on push, so a message the program would reject is
  refused there and logged.
- **Host reads** split the stream itself (`protocol-lines.ts`), never with
  `Gio.DataInputStream.read_line_async`, which buffers a line without limit.
- **Program reads** on a thread of their own into a channel of **16**
  messages that blocks when full: a stalled UI stops the reader, the pipe
  fills, and the host's queue coalesces. Never an unbounded channel.
- **Program writes** go through a channel of **64** messages to a writer
  thread; when it is full the message is dropped and counted (a host that
  does not read is a shell that is stuck), so the UI thread never blocks.

## A hung program

A hung program (alive, reading nothing, drawing nothing) cannot hurt the
shell: with the rules above, its writes stop at 64 KiB and its queue stays
bounded. But nothing else would notice it: an idle program sends nothing at
all, so silence is normal. The user would be left with a frozen dock for the
session. So the host detects it:

- After the handshake, the host sends `ping` with a new `id` every
  **15 s**, only when no ping is outstanding.
- The program answers `pong` with the same `id` from its UI thread, after
  handling every message it received before the ping (pings go through the
  same channel), so a pong shows that the UI runs and the inbox drains. The
  exception is `stack` and `subfolder` pages, which are drawn in the
  background and reach the UI when they are made: a pong may overtake a
  page sent before its ping.
- No matching `pong` **10 s** after the ping was queued: the program is
  hung. The host logs it once, kills it (SIGKILL) and counts a death. A
  `pong` with another id is ignored. This deadline and the hello's run below
  the host's reads: in a busy shell the verdict is late rather than wrong;
  only an answer in the deadline's last few milliseconds can miss it (the
  host starts its reads at least 4 ms apart).
- A flooding program, whose pongs may be dropped, is not left to the ping:
  the flood rule (Lines) kills it about a second into its flood.

A program stopped in a debugger is killed this way too.

Evidence (devpc, gjs 1.88, no display, `prlimit --core=1:1`, `env -i`):

- `F_GETPIPE_SZ` on a new pipe: 65536 bytes.
- `write_all_async` of a `Uint8Array` is not safe: `Gio.Subprocess` leaves
  the pipe blocking, so a line larger than its room held the main loop until
  the program read (2 s for one that read nothing for 2 s), and what did not
  fit at once was written from memory GJS had freed (wrong bytes from a full
  pipe; "Bad address" at 4 MiB). Hence the host's own writer.
- A synchronous `write_all` to that blocking pipe: stuck after 65536 bytes
  until `timeout` killed it (status 124).
- `read_line_async` on a child writing 64 MiB with no newline: RSS 45180 to
  111024 kB, stream buffer grown to 128 MiB. Hence the host's own splitter.
- The live `gnome-shell`'s `SigIgn` mask is `0000000001001000`: SIGPIPE is
  ignored, so writing to a program that died is an error, not a signal.

## Exit statuses

How the program ends tells the host what happened (`src/exit.rs`):

| Status | When |
|---|---|
| 0 | stdin ended: the host is gone, or never said `hello` |
| 1 | a failure the host cannot fix: the dock window could not open or was closed, stdin could not be read (an error, not its end), the program's `hello` could not be written, or a bug |
| 2 | the command line was wrong (the only argument is `--version`) |
| 3 | the host's first line was not `hello` of this version (see Handshake) |
| 4 | no Wayland display (`WAYLAND_DISPLAY` unset, or no compositor there), or the compositor went away |

Every status but 0 comes with one line on stderr saying why. After the
`hello`, a stdout that cannot be written is logged and stops the writer,
but not the program: a host that closed its end is gone, and stdin ends
next (status 0). A death by signal is the host's to count as any other.
`efny-dock --version` prints `efny-dock <version>` on stdout and exits 0
without reading stdin or opening a display (the installer runs it).

## Settings

Which of the extension's `dock-*` settings each end follows, and how (the
`config` fields above, the tiles and pages the host sends), is in [PROTOCOL-SETTINGS.md](PROTOCOL-SETTINGS.md), the
rest of this description.

## Fixtures

`protocol-fixtures.jsonl`: one JSON record per line. The first is
`{"header": {version, maxLineBytes, maxDepth, exitProtocol}}`. The rest are
cases: `from` (`host` or `program`, who sends the line), `expect` (`ok` or a
rejection class), the line as `line` (a string) or `bytes` (an array of byte
values, for lines that are not UTF-8), `padTo` (pad the line with spaces
before its last byte to that many bytes), `canonical` (for an accepted line
whose re-encoding differs from it, what it must encode to), `at` (for
`bad-field`, the path) and `note`. Both ends' tests decode every case, check
the class and path, re-encode the accepted ones and compare them as JSON
with the line or its `canonical`, and check that every message of each
direction and every class has a case. Add a case for every new message or
rule.
