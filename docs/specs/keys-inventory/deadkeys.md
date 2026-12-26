# Dead keys

On a Mac, Option-E types nothing visible until the next key, which then
gets an acute accent. Linux apps get no dead-key events from cabbie, so the
Option-character tables imitate one: the accent is typed and selected, and
the next key either replaces the selection with the composed character or
leaves the accent in place.

## The variable

`deadkey`, string, default `""`, `reset = "next_key"`. Its value is the
pending accent as `U+XXXX`, or empty when none is pending.

```
[state.deadkey]
type = "string"
default = ""
reset = "next_key"
```

## Flow

1. **Arm.** An Option-character row for an accent key (in
   `option-chars-us.md` or `option-chars-abc.md`) sends
   `[unicode(U+XXXX), Shift-Left, set(deadkey="U+XXXX")]`: it types the
   accent, selects it, and sets the variable.
2. **Compose.** On the next key press, the per-accent section for that
   accent and layout (`deadkeys.<layout>.u<xxxx>`, slot
   `keymaps/10-deadkeys.toml`) types the composed character. Typing replaces
   the selected accent. Some characters have no precomposed form and are
   typed as a base letter followed by combining marks.
3. **Re-arm.** Another accent key while one is pending types the pending
   accent (leaving it in place), then arms the new one
   (`deadkeys.abc.rearm`, and the five U.S. accent rows in
   `deadkeys.escape`).
4. **End.** Keys in `deadkeys.escape` type the pending accent again (which
   collapses the selection and keeps the accent), then do their normal job.
   Escape, Space and Delete stop there, so the accent alone is typed. Every
   letter, digit and punctuation key, with or without Shift, is typed after
   the accent; Tab, Enter, Backspace, the arrows, Cmd-A/C/V/X/Z and app
   switching keep their usual output.
5. **Clear.** Any other key (for example Cmd-S, or a function key) clears
   the variable and does its usual job, leaving the accent typed and
   selected. That is `reset = "next_key"`. The source does it with a rule
   that matches every key press and clears the variable as a side effect;
   cabbie needs no rule for it.

Per-accent sections are gated on both the variable and the layout setting,
so switching `option_chars` while an accent is pending sends the next key
to the `deadkeys.escape` rows only.

## Accent values

The values that can be set, from both layouts' Option tables. Three
accents have two code points in the per-accent Context (`U+030F` and
`U+02F5`, `U+0311` and `U+1D16`, `U+0330` and `U+02F7`); only the second of
each is ever set, so the first is listed for completeness and never occurs.

`U+002C`, `U+002D`, `U+002E`, `U+0060`, `U+00A8`, `U+00AF`, `U+00B4`,
`U+00B8`, `U+0294`, `U+02BC`, `U+02C0`, `U+02C6`, `U+02C7`, `U+02CD`,
`U+02D8`, `U+02D9`, `U+02DA`, `U+02DB`, `U+02DC`, `U+02DD`, `U+02F5`,
`U+02F7`, `U+1D16`, `U+2038`, `U+2116`

The `deadkeys.escape` and `deadkeys.abc.rearm` Contexts list every value,
which makes them "any accent pending". keys.md's `state` condition takes a
value; a list of values is an extension (gaps.md G5).

## Tests

`deadkeys/compose`: `option_chars = "us"`, Option-E → accent typed and
selected; E → `unicode(U+00E9)`.
`deadkeys/space-keeps-accent`: Option-E, Space → `unicode(U+00B4)` only.
`deadkeys/letter-after-accent`: Option-E, Q → `unicode(U+00B4)`, then `Q`.
`deadkeys/other-key-clears`: Option-E, Cmd-S → `Ctrl-S`, and the variable
is empty afterwards.
`deadkeys/rearm`: Option-E, Option-U → `unicode(U+00B4)`, then
`U+00A8` typed and selected.
