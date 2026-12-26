# Lessons

Each lesson in keys-defaults.md ("Lessons the defaults must keep"), the
inventory rows that carry it, and the named test it gets. Tests are written
`lesson/<name>`; each lists its context, keys and expected output.

| Lesson | Rows | Test |
|---|---|---|
| Thunderbird: Cmd-Delete only in compose windows | `apps.thunderbird-compose` `Cmd-Delete`; absent from `apps.thunderbird-main` | `lesson/thunderbird-cmd-delete`: in `thunderbird` titled `Write: (no subject)`, Cmd-Delete → `[Shift-End, Delete]`; titled `Inbox - Mozilla Thunderbird`, Cmd-Delete has no row and goes out through the role default as `Ctrl-Delete` |
| Gecko ignores Ctrl-Shift-Backspace | `apps.thunderbird-compose`, `browsers.firefox` `Cmd-Backspace` → `[Shift-Home, Backspace]`; `editors.vscode` → `[Shift-Home, Delete]`; `gui.all-apps` → `Ctrl-Shift-Backspace`; `terminals.general` → `Ctrl-U` | `lesson/cmd-backspace`: one case per app family |
| Ptyxis and Konsole SIGINT | `terminals.sigint-preventer` `Cmd-C` → `Ctrl-Insert` | `lesson/sigint-copy`: in `org.gnome.Ptyxis`, Cmd-C → `Ctrl-Insert`; in `gnome-terminal`, Cmd-C → `Ctrl-Shift-C` |
| VS Code: copy in the embedded terminal | `editors.vscode` `Cmd-C` → `Ctrl-Insert` | `lesson/vscode-copy` |
| VS Code: Alt-F19 before Option word moves | `editors.vscode` `Option-Left`, `Option-Right` and their Shift forms | `lesson/vscode-alt-menu`: Option-Left → `[Alt-F19, Ctrl-Left]` |
| VS Code: physical Ctrl-C and Ctrl-X stay Ctrl | `editors.vscode-ctrl` `Ctrl-C`, `Ctrl-X` | `lesson/vscode-real-ctrl`: Ctrl-C → `Ctrl-C`, not `Super-C` |
| Firefox: Cmd-1…9 select tabs | `browsers.firefox` `Cmd-1` … `Cmd-9` → `Alt-1` … `Alt-9` | `lesson/firefox-tab-numbers` |
| Firefox: Shift-Cmd-Minus and Shift-Cmd-Equal ignored | `browsers.firefox` | `lesson/firefox-shift-zoom` |
| Firefox: menu-key focus | not a key rule: cabbie doctor reports `ui.key.menuAccessKeyFocuses`; the 1 s suspend timeout for `@browsers_firefox` (settings.md) is the key-side half | `lesson/firefox-suspend` (same as `settings/suspend-firefox`) |
| Cmd-H blocked unless a desktop supplies minimize | `gui.all-apps` `Cmd-H` → `ignore`; `desktops.gnome` `Cmd-H` → `Ctrl-Alt-Super-H` (the EscapeFromNY extension's hide-app binding); the other desktop sections | `lesson/cmd-h`: no desktop → nothing emitted; `desktop = "gnome"` → `Ctrl-Alt-Super-H` |
| Cmd-Q | `gui.all-apps` → `Alt-F4`; `browsers.all` and `browsers.brave` → `Ctrl-Q`; `browsers.chrome` → `Alt-F4`; `desktops.gnome` → `Ctrl-Alt-Super-Q` (the EscapeFromNY extension's quit-app binding), after the browsers | `lesson/cmd-q`: `org.gnome.Calculator` → `Alt-F4`; `firefox` → `Ctrl-Q`; `google-chrome` → `Alt-F4`; `brave-browser` → `Ctrl-Q`; with `desktop = "gnome"`, `org.gnome.Calculator` → `Ctrl-Alt-Super-Q` and the browsers unchanged |
| Option-Tab never opens the switcher | `gui.all-apps` `Option-Tab` → `ignore`, which applies in terminals as well (gaps.md S3) | `lesson/option-tab`: in `org.gnome.Calculator` and in `gnome-terminal` |
| Enter-to-rename resets | every `set(enter_rename=true)` row; [enter-to-rename.md](enter-to-rename.md) | `enter-to-rename/*` |
| Menu macros need their pauses | `fm.krusader`, `fm.pcmanfm-qt`, `browsers.vivaldi` rows with `sleep(…)`. `fm.spacefm` has no paced row (gaps.md S7) | `lesson/menu-macro-pacing`: the emitted sequence includes each pause; `fm.spacefm` `Cmd-Comma` → `[Alt-V, P]` with no pause |
| JDownloader by title | `@jdownloader` second rule | `lesson/jdownloader-title`: class `java-lang-Thread`, title `JDownloader 2`, Cmd-Comma → `Ctrl-P` |
| Dolphin before KF6 | `fm.dolphin-pre-kf6` `Shift-Cmd-N` → `F10` | `lesson/dolphin-new-folder`: in `dolphin` with `desktop = "kde"`, `desktop_version = "5"` → `F10`; `"6"` → `Ctrl-Shift-N` |
| TTY switching | `gui.all-apps.gui-only` and `terminals.general` `Ctrl-Cmd-F1` … `F7` → `Ctrl-Alt-F1` … `F7` | `lesson/tty` |

## Lessons the spec does not list

Behaviors found while writing the inventory that look odd without the
reason. They should get the same treatment.

| Lesson | Rows | Test |
|---|---|---|
| Physical Ctrl-Space stays a layout switch in terminals | `terminals.gnome` `Ctrl-Space` → `bind(Super-Space)` | `lesson/terminal-input-source` |
| Left Option reaches level 3 before any app rule | `level3.left-option`; Option-letter rows in `editors.sublime*` and `editors.vscode-ctrl-cbk` are only reachable with `level3_left_alt` off | `lesson/level3-wins`: in `sublime_text`, `kbtype = "ibm"`, Option-C → `AltGr-C`; with the feature off, the Sublime row |
| The Option-character tables stay out of terminals | `optchars.*` Context | `lesson/optchars-terminal`: `option_chars = "us"`, in `gnome-terminal`, Option-E → `Alt-E` |
| Terminal rules win in terminals over desktop rules | rows marked "shadowed under test 2" in `desktops-*.md` and every-app.md | `lesson/terminal-precedence`: `desktop = "sway"`, Cmd-Q → `Ctrl-Shift-Q` (`terminals.sway`) in `gnome-terminal`; `Ctrl-Q` (`desktops.sway`) in `org.gnome.Calculator`; `Ctrl-Q` in `gnome-terminal` with `features_off = ["terminal_ergo"]`, where the desktop rule applies in the terminal. The sway Cmd-Q pair is the only desktop row whose shadowing terminal row has a different output; the other pairs (`desktops.kde` and `desktops.xfce` against their terminal sections) give the same output either way, so they cannot tell the rules apart. (`terminals.fedora-gnome` keeps Cmd-H as `Super-H` in terminals on Fedora and AlmaLinux, ahead of `desktops.gnome`'s `Ctrl-Alt-Super-H`; `desktops.gnome`'s tests do not set a distro, so no row notes it.) |
| NumLock is Clear while the numpad is forced | `gui.numlock-forced`, `gui.numlock-plain`, `modmaps.forced-numpad` | `lesson/numpad-clear` |
| A Cmd-W that closes a preference window also re-arms Enter-to-rename | `dialogs.escape`, `dialogs.closewin*` | `lesson/dialog-close-rearm` |
