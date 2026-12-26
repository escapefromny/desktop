# Diagnostics

Tap-count diagnostics, always last. Notation, columns and the Context/Slot/Test lines are defined in [README.md](README.md). Sections appear in precedence order: an earlier section wins.

### Diagnostics by tap count

Section: `diagnostics.multitap` · Slot: `keymaps/99-diagnostics.toml` · position 1

Context: `{ context = ["gui", "terminal"] }`

Test: `[{ app = "org.gnome.Calculator" }, { app = "gnome-terminal" }]`

Last in order. The source also keeps it active in remote clients, where roles are off (gaps.md G10). In the source these are tap-count actions; `tap_interval` defaults to 0.25 s and `min_tap_delay` to 0.07 s (keymapper defaults, not set by the config).

| Mac shortcut | Linux output | Effect | Why |
|---|---|---|---|
| `Shift-Option-Cmd-H` | `multitap(Ctrl-Alt-Shift-H, builtin(diagnostics), log(<line>))` | one tap: the chord itself; two taps: diagnostics; three taps: a log line only | alternate trigger; Log-only tap is not in keys.md (gaps.md G8). |
| `Shift-Option-Cmd-I` | `multitap(Ctrl-Alt-Shift-I, builtin(diagnostics))` | one tap: the chord itself; two taps: the diagnostics notification |  |
| `Shift-Option-Cmd-T` | `multitap(Ctrl-N, text(<context report>), [text("tap 3"), Enter, Enter], [text("tap 4"), Enter, Enter], [text("tap 5"), Enter, Enter])` | one tap: new window; two taps: type a context report; three to five taps: type a short line naming the tap count, then two Enters | macro self-test; Text built from the current context is not in keys.md (gaps.md G7). |
