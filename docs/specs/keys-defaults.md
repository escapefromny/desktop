# Spec: cabbie shipped defaults

Status: accepted
Owner: Brandon Sneed
Parent: [keys.md](keys.md)

## Summary

This spec defines what cabbie ships in `/usr/share/escapefromny/keys/`. The
goal is **behavioral** parity with Toshy config `20260726`, the version
installed on buildserver: with the same keyboard and the same app focused,
the same keystrokes do the same thing.

That config has:

- 198 keymaps and modmaps,
- 1,461 combo entries, of which 489 are dead-key combos and 188 are
  Option-character combos,
- 92 modmap key entries.

The defaults are written clean-room. Toshy is GPL-3.0, and cabbie keeps its
own license, so no Toshy code, config text, comments or curated lists go into
any cabbie repo (see Clean-room process). Every Toshy behavior is covered,
except for the intentional divergences listed below.

## Behavior

### Clean-room process

1. **Inventory (reads Toshy).** One author, who may read Toshy's config,
   writes a behavior inventory under `docs/specs/keys-inventory/`, in their
   own words. It has one file per app or area. Each entry states:
   - the context (app, window kind or desktop),
   - the Mac shortcut,
   - the intended effect,
   - the Linux keystrokes that achieve it,
   - why, when the reason isn't obvious.

   Entries describe what happens. They are not copied from Toshy's code,
   comments, names or ordering. App identifiers (wm_class and app_id values)
   and Linux shortcuts are facts about the apps, and they can be stated.
2. **Defaults (never reads Toshy).** Implementers write the TOML only from
   the inventory, this spec, keys.md, and the apps' and desktops' own
   documentation. They never open Toshy's source, its config or its parity
   dump.
3. **Parity check (local only).** A tool on a machine with Toshy installed
   compares behavior and reports gaps as a list of contexts and Mac
   shortcuts. Gaps feed back into the inventory. The tool's output is never
   committed.

This separation is the point. Whoever reads Toshy writes descriptions;
whoever writes the defaults writes from descriptions.

### Describing Toshy behavior in cabbie terms

This guide is for the inventory author, and for the local parity tool.
Toshy writes its keymaps against the keys *after* its own modmaps have run.
In its GUI context the Cmd key arrives as Right Ctrl, and physical Ctrl
arrives as Super. cabbie writes keymaps against roles instead (see keys.md,
Roles), so the input side of every combo is translated by this table:

| Toshy input (GUI context) | Toshy input (terminal context) | cabbie role |
|---|---|---|
| `RC-` | `RC-` | `Cmd-` |
| `Super-` | `LC-` | `Ctrl-` |
| `Alt-`, `LAlt-` | `Alt-` | `Option-` |
| `RAlt-` | `RAlt-` | `ROption-` |
| `Shift-` | `Shift-` | `Shift-` |
| `C-` (rare, e.g. `C-comma`) | `C-` | `Cmd-` |

On the output side, combos keep Toshy's Linux modifiers: `C-` becomes
`Ctrl-`, and `Alt-`, `Super-` and `Shift-` keep their names. When Toshy
emits `RC-x` as an output (as in Brave's and Ghostty's keymaps), cabbie
emits `Ctrl-x`.

Toshy keymap features translate as follows:

| Toshy | cabbie |
|---|---|
| `[bind, C(...)]` | `{ bind = ... }` |
| `sleep(n)` | `{ sleep_ms = ... }` |
| `ST()` | `{ text = ... }` |
| `UC()` / `UCS()` | `{ unicode = ... }` |
| `ignore_combo` | `"ignore"` |
| `None` | `"ignore"` |
| `C(x): C(x)` shadowing | `"pass"`, or the same chord |
| `iEF2(...)` | `latch` and `set` on state `enter_rename` |
| `setDK()` / `getDK()` | string state `deadkey` (`reset = "next_key"`) and `"$deadkey"` |
| `MultiTap` | `multitap` |

Toshy conditions translate as follows:

| Toshy condition | cabbie `when` |
|---|---|
| `cnfg.screen_has_focus` | implicit (keys.md, Keymaps and modmaps) |
| `ctx_ovl_<flag>` | `feature = "<flag>"` |
| `ctx_kbd_is_<type>` | `kbtype` |
| `ctx_app_is_terminal` / `ctx_app_is_remote` | `context` |
| `matchProps(clas=…, name=…, not_name=…, devn=…, numlk=…)` | `app`, `title`, `not_title`, `device`, `numlock` |
| `DESKTOP_ENV`, `DISTRO_ID` and `DE_MAJ_VER` tests | `desktop`, `distro`, `desktop_version` |

### Intentional divergences

These eleven are the only parity exceptions.

1. **PC keyboards map by label** (`pc_layout = "label"`): the Windows key is
   Cmd and Alt is Option. Toshy maps PC keyboards by position, with Alt as
   Cmd. This is Brandon's decision, made 2026-11-26. It makes a laptop's
   built-in keyboard behave like an external Apple keyboard. Entries gated
   on `kbtype = windows` still port, and the parity fixture runs them with
   `pc_layout = "position"`.
2. **Virtual devices are not grabbed by default**, so Toshy's device
   autodetection is not followed for them.
3. **The deprecated `isDoubleTap` helper and Toshy's commented-out keymaps
   are not ported.** Only live code counts toward parity.
4. **Option special characters are on by default** (`option_chars = "us"`,
   the macOS U.S./ABC layout), where Toshy defaults to `Disabled`. This is
   Brandon's decision, made 2026-11-26. The keymaps themselves are
   unchanged, and the ABC Extended set stays one setting away.
5. **Diagnostics is GUI and terminal only.** Toshy's diagnostics keymap is
   also active in remote clients, where roles are off, so it fires on the
   plain modifier keys there. cabbie's diagnostics keymap does not apply in
   the `remote` context. This is Brandon's decision, made 2026-11-26.
6. **`multi_lang` follows keys.md** (Roles) as written: with it on, Right
   Option and Right Cmd are their own roles on every keyboard type. Toshy's
   right-key quirks with `multi_lang` on (a right Super acting as the Ctrl
   role in GUI apps, and Right Ctrl acting as Cmd) are not ported. This is
   Brandon's decision, made 2026-11-26.
7. **Enter-to-rename resets on app change**, as keys.md (State) says.
   Toshy resets it on the next key press in another app instead. The spec's
   rule wins.
8. **The diagnostics macro texts are cabbie's own wording**, not Toshy's.
9. **The Remmina main window is not a remote client.** The `remotes` group
   excludes it by title (Groups), so there the context is `gui` and roles
   stay on. Toshy's live remote check matches Remmina by app alone, so its
   main window counts as remote too. The spec's rule wins; every other
   Remmina window, a connection included, stays remote.
10. **Role outputs use the left-hand key** (keys.md, Roles). Toshy emits the
    right-hand Ctrl for the Cmd role and the right-hand Super for the right
    Ctrl key. Only an app or binding that tells left from right sees the
    difference. This is Brandon's decision, made 2026-11-26.
11. **The Fn role has no output** (keys.md, Roles). Toshy passes the Fn key
    through on every keyboard type. This is Brandon's decision, made
    2026-11-26.

Physical Ctrl in GUI apps matches Toshy: it emits Super by default
(Brandon's decision, 2026-11-26, reversing an earlier choice to keep it as
Ctrl). Cmd-Space matches Toshy too: it emits `Shift-Ctrl-Space`, which the
install binds to the overview, and resets the Enter-to-rename latch. The
`launcher` setting can override it.

### Ordering

The shipped files keep Toshy's precedence, which is file order: an earlier
keymap wins. cabbie expresses that order through file names:

| File | Toshy keymaps (in order) |
|---|---|
| `modmaps/00-context.toml` | Context pre-check (dropped: cabbie computes context once per focus change) |
| `modmaps/10-hardware.toml` | Media arrows fix; Forced numpad; GTK3 numpad nav fix |
| `modmaps/20-multipurpose.toml` | Enter2Cmd; every multipurpose Caps mode; AltGr on Menu key; Left Cmd/Opt tap-is-Super (Mac and Win) |
| `modmaps/30-capslock.toml` | Plain Caps-mode modmaps (L-Ctrl displacement, lctrl_role_swap, cmd) |
| `modmaps/40-roles.toml` | GUI and terminal modmaps for IBM, Chromebook, Win and Mac, including the multi_lang variants. These become role tables per kbtype, plus the multi_lang rules. |
| `keymaps/10-deadkeys.toml` | DK-ABC (25 accents), DK-US (5), Escape actions for dead keys (ABC overrides and general), tripwire (dropped: handled by `reset = "next_key"`) |
| `keymaps/15-option-chars.toml` | OptSpecialChars ABC and US (`setting.option_chars`) |
| `keymaps/20-user-hardware.toml` | User hardware keys (empty placeholder); level-3 via Left Alt (`feature = "level3_left_alt"`) |
| `keymaps/30-apps.toml` | Thunderbird compose; Thunderbird non-compose; Angry IP Scanner; Transmission; JDownloader; Totem; Eye of GNOME; LibreOffice Writer |
| `keymaps/35-filemanagers.toml` | Per-file-manager overrides (Caja, COSMIC Files, DDE, Dolphin pre-KF6, Dolphin dialogs, Dolphin, Pantheon, Krusader, Nautilus Create Archive, Nautilus, Nemo, PCManFM-Qt desktop, PCManFM-Qt, PCManFM, Peony-Qt, SpaceFM Find, SpaceFM, Thunar); XDG file dialogs; General File Managers |
| `keymaps/40-browsers.toml` | Firefox; Zotero; Vivaldi settings; Vivaldi; Falkon; Brave; Chrome; General Web Browsers |
| `keymaps/45-editors.toml` | JetBrains; Wordwise (not VSCode); the four VSCode keyboard-type and Sublime-in-VSCode overrides; VSCodes; Sublime Text (three); Kate; xed; KWrite close dialog; KWrite; GNOME Text Editor |
| `keymaps/50-dialogs.toml` | Cmd-W sends Escape; Cmd-W sends Super-Q (Manjaro GNOME); Cmd-W sends Alt-F4; tab nav fix for Ctrl-Tab apps; tab nav fix for Ctrl-Alt-PgUp apps |
| `keymaps/60-terminals.toml` | Konsole tabs; Elementary/kitty tabs; SIGINT preventer; Alacritty; Contour; COSMIC Terminal; Deepin; EscapeFromNY Terminal; Ghostty; Hyper; kitty; Konsole; Terminology; Wave; Xfce4; GenTerms overrides per distro and DE; General Terminals |
| `keymaps/70-gui-overrides.toml` | Cmd-. outside terminals; GenGUI Chromebook/IBM; GenGUI not-Chromebook; GenGUI per distro and DE (31 keymaps, GNOME and Ubuntu included) |
| `keymaps/90-general-gui.toml` | General GUI |
| `keymaps/99-diagnostics.toml` | Diagnostics (multitap) |

### Groups

`groups.toml` is compiled from the apps' own identifiers (wm_class and
app_id, as each app reports them), case-folded. The inventory names which
apps each group must cover, and Toshy's coverage is the checklist, but its
lists are not copied. The groups are:

- `terminals` (48 patterns, including `.*ghostty.*` and `.*Ptyxis.*`)
- `sigint_preventer`: Ptyxis and Konsole
- `vscodes`: code, code-oss, cursor and vscodium
- `sublimes`
- `jetbrains`: `jetbrains-(?!.*toolbox).*`. This needs a negative lookahead,
  which Rust's `regex` crate doesn't support, so it is expressed as
  `app = "jetbrains-.*"` plus `not_app = "jetbrains-.*toolbox.*"`.
- `transmissions`, `jdownloader`, `thunderbirds`
- `thunderbird_compose_titles`: `Write:.*` and `Compose:.*`. These are
  localized; a wrong pattern silently drops the compose window into the
  non-compose keymap.
- `remotes`: AnyDesk, Boxes, Connections, Remmina, NX, qemu, Spicy,
  virt-manager, VirtualBox, xfreerdp and Wfica. The Remmina main window is
  excluded by title.
- `browsers_chrome`, `browsers_firefox` (including `firefox_.*`, Zen and
  LibreWolf), and `browsers` (both of those, plus Discord and Epiphany)
- `filemanagers` (16)
- `dialogs_escape` (20 class and title rules) and `dialogs_closewin` (10)
- `file_open_save_dialogs`
- `tab_ctrl_tab`, `tab_ctrl_alt_pgup`
- `dolphin_enter_is_enter` (dialog titles)

### Device entries

The shipped `settings.toml` has one `devices.override` entry:
`Keychron Keychron K3` is `apple`. Under the default `pc_layout = "label"`
it changes nothing, because the K3 resolves to `apple` anyway. Under
`"position"` it keeps the K3 an Apple keyboard, as Toshy does.

### Lessons the defaults must keep

These behaviors look odd until you know why. Each one must be in the
inventory and in the defaults, and each gets a named test.

- **Thunderbird.** `Cmd-Delete` (delete to end of line) is allowed only in
  compose windows, matched by title. In the message list,
  Shift-End + Delete deletes every message to the end of the folder.
- **Gecko** (Firefox, Thunderbird) ignores Ctrl-Shift-Backspace, so
  `Cmd-Backspace` there is `Shift-Home, Backspace`. VSCode is
  `Shift-Home, Delete`. General GUI is `Ctrl-Shift-Backspace`, and terminals
  are `Ctrl-U`.
- **Ptyxis and Konsole SIGINT.** In these two, `Cmd-C` becomes
  `Ctrl-Insert` (keys.md, Errors and edge cases).
- **VSCode.**
  - `Cmd-C` becomes `Ctrl-Insert`, so copy works in the embedded terminal.
  - Option word navigation is prefixed with `Alt-F19`, which defeats
    Electron's Alt menu focus.
  - Physical Ctrl-C and Ctrl-X pass through as real Ctrl, for SIGINT and
    nano.
- **Firefox.**
  - `Cmd-1`…`Cmd-9` map to `Alt-1`…`Alt-9`.
  - Shift-Cmd-Minus and Shift-Cmd-Equal are ignored, so they can't be
    confused with tab navigation.
  - Users should also set `ui.key.menuAccessKeyFocuses=false`. `cabbie
    doctor` reports this but does not change it.
- **Cmd-H** is blocked unless a desktop override supplies one. Leaking
  Ctrl-H fires Replace in VSCode. On GNOME, Cmd-H, Option-Cmd-H and Cmd-Q
  go to the EscapeFromNY extension's `hide-app`, `hide-others` and
  `quit-app` keybindings (`Ctrl-Alt-Super-H`, `Ctrl-Alt-Shift-Super-H`,
  `Ctrl-Alt-Super-Q`), which do nothing without the extension, and Cmd-M
  is GNOME's minimize (`Super-H`) (menu-sources plan, B1-8).
- **Cmd-Q** is `Alt-F4` in General GUI elsewhere, and `Ctrl-Q` only where an
  app keymap says so (browsers, Brave).
- **Shift-Cmd-4** opens GNOME's screenshot UI (`Print`, area selection) and
  KDE's region capture (`Shift-Super-Print`) (B1-9).
- **Shift-Cmd-Q** opens the log-out dialog, as on macOS: `Ctrl-Alt-Delete`,
  the default of GNOME's `logout` binding, wherever Ctrl-Cmd-Q locks the
  screen (`Super-L`): GUI apps on Ubuntu and on Fedora or AlmaLinux with
  GNOME, and terminals on Ubuntu or Fedora with GNOME (system-menu plan,
  Brandon, 2026-12-13).
- **Option-Tab** is ignored in GUI apps and terminals, so Option can never
  open the window switcher.
- **Enter-to-rename** resets whenever a task-switch or launcher action fires
  (Toshy's `iEF2NT()`) and whenever the app changes. Dialog title rules force
  Enter to stay Enter.
- **Krusader, PCManFM-Qt and Vivaldi** reach some actions only through menu
  macros. Their `sleep_ms` pacing is load-bearing. SpaceFM's one menu macro
  has no pauses, and ships without them.
- **JDownloader** sometimes reports class `java-lang-Thread` after an
  auto-update, so it is matched by title as well.
- **Dolphin pre-KF6.** New folder is F10 before KDE Frameworks 6; in KF6, F10
  opens the main menu. This is gated on `desktop_version`.
- **TTY switching.** Ctrl-Cmd-F1…F7 (Ctrl-Cmd in terminals) map to
  Ctrl-Alt-F1…F7, so the Linux virtual consoles stay reachable from the
  usual key positions.

## Interfaces

The shipped tree is plain TOML under `/usr/share/escapefromny/keys/`, in the
layout keys.md defines. Its file names are a stable interface: a user
replaces a shipped file by creating a file of the same name, so renaming a
shipped file breaks the overrides people have already made.

## Errors and edge cases

- **A Toshy behavior that can't be expressed in cabbie's vocabulary.** This
  blocks parity. The vocabulary is extended instead, and the behavior is not
  quietly dropped. The only allowed exceptions are the intentional
  divergences above.
- **A group regex that needs lookaround.** It is rewritten as a pattern
  paired with a `not_` pattern, like `jetbrains` above.
- **Desktop-gated keymaps for desktops cabbie has no focus source for.**
  They ship anyway and stay inert there, because without a focus source the
  app conditions never match.

## Constraints

- The defaults contain no code and no user data.
- No cabbie repo contains Toshy code, config text, comments, curated lists,
  or output from the parity tool. Reviews check for this.
- Every shipped file passes `cabbie check`.
- The parity target is pinned to Toshy `20260726`. Following later Toshy
  changes is a deliberate spec change, done by updating the inventory.

## Out of scope

- Toshy's KDE, wlroots and COSMIC window-context providers. The keymaps
  gated on those desktops still port.
- Toshy's own preferences and tray windows.
- Machine-specific keymaps keyed on Toshy's `MACHINE_ID`.

## Test plan

- **Inventory tests.** Every inventory entry becomes a `cabbie test` case,
  generated from the inventory files and committed. Each case sets up the
  entry's context and asserts the entry's Linux keystrokes. This is the
  committed parity test, and it is written entirely in cabbie's own words.
- **Lessons.** Each item under "Lessons the defaults must keep" gets its own
  named case, so a regression shows up by name.
- **Local parity check.** See keys.md, Test plan. It runs only where Toshy
  is installed, and its gap report goes back into the inventory.

## Open questions

None beyond keys.md.
