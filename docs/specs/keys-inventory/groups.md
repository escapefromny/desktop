# Groups

A group is a list of rules. A rule matches when every field it has matches: `app` and `not_app` against both wm_class and app_id, `title` and `not_title` against the window title. All patterns are anchored (the whole value must match) and case-insensitive. A group matches when any of its rules matches. `when` refers to a group as `@name`.

Rules with a `title` or `not_title` field go beyond keys.md, where groups hold app patterns only (gaps.md G9). Lookaround is never used: where a negative match is needed it is a separate `not_` field.

Identifier lists are alphabetized. Every value is a fact about the app as it reports itself.

## `browsers`

Every browser: both groups above plus Discord and Epiphany. 34 rules.

`.*ungoogled_chromium`, `brave-browser`, `chromium`, `chromium-browser`, `discord`, `epiphany`, `falkon`, `firedragon`, `firefox`, `firefox developer edition`, `firefox-esr`, `firefox-nightly.*`, `firefox_.*`, `firefoxdeveloperedition`, `floorp`, `google-chrome`, `io.github.ungoogled_software.ungoogled_chromium`, `librewolf`, `microsoft-edge`, `microsoft-edge-dev`, `mullvad browser`, `navigator`, `org.deepin.browser`, `org.gnome.epiphany`, `org.kde.falkon`, `org.mozilla.firefox`, `vivaldi.*`, `waterfox`, `zen`, `zen-alpha`, `zen-beta`, `zen-bin`, `zen-browser`, `zen-twilight`

## `browsers_chrome`

Chromium-family browsers. 12 rules.

`.*ungoogled_chromium`, `brave-browser`, `chromium`, `chromium-browser`, `falkon`, `google-chrome`, `io.github.ungoogled_software.ungoogled_chromium`, `microsoft-edge`, `microsoft-edge-dev`, `org.deepin.browser`, `org.kde.falkon`, `vivaldi.*`

## `browsers_firefox`

Gecko browsers. 19 rules.

`firedragon`, `firefox`, `firefox developer edition`, `firefox-esr`, `firefox-nightly.*`, `firefox_.*`, `firefoxdeveloperedition`, `floorp`, `librewolf`, `mullvad browser`, `navigator`, `org.mozilla.firefox`, `waterfox`, `zen`, `zen-alpha`, `zen-beta`, `zen-bin`, `zen-browser`, `zen-twilight`

## `dialogs_closewin`

Preference-style windows where Cmd-W should close the window (Alt-F4). 10 rules.

| app | not_app | title | not_title |
|---|---|---|---|
| `angry.*ip.*scanner` |  | `fetchers.*\|edit.*favorites.*` |  |
| `com.mattjakeman.extensionmanager\|extension-manager` |  |  | `extension manager` |
| `fr.handbrake.ghb` |  |  | `handbrake` |
| `gnome-control-center` |  |  | `settings` |
| `gnome-terminal-pref.*` |  | `preferences.*` |  |
| `gnome-terminal.*` |  | `preferences.*` |  |
| `org.kde.kate` |  | `configure.*kate` |  |
| `pcloud` |  |  |  |
| `systemsettings` |  | `download new.*system settings` |  |
| `totem` |  |  | `videos` |

## `dialogs_escape`

Preference-style windows where Cmd-W answers with Escape. 20 rules.

| app | not_app | title | not_title |
|---|---|---|---|
| `.*nautilus` |  | `.*properties\|preferences\|create archive\|rename.*files` |  |
| `.*ptyxis.*` |  | `preferences` |  |
| `angry.*ip.*scanner` |  | `ip.*address.*details.*\|preferences.*\|scan.*statistics.*\|edit.*openers.*` |  |
| `atoms` |  | `preferences\|shortcuts\|about\|atoms` |  |
| `com.github.rafostar.clapper` |  | `preferences` |  |
| `com.transmissionbt.transmission.*\|transmission-gtk\|transmission-qt` |  |  | `transmission` |
| `dolphin\|org.kde.dolphin` |  | `configure.*dolphin.*` |  |
| `epiphany\|org.gnome.epiphany` |  | `preferences` |  |
| `gnome-text-editor\|org.gnome.texteditor` |  | `preferences` |  |
| `io.github.celluloid_player.celluloid` |  | `preferences` |  |
| `konsole\|org.kde.konsole` |  | `configure.*konsole\|edit profile.*konsole` |  |
| `krusader\|org.kde.krusader` |  | `properties.*krusader` |  |
| `org.gnome.shell.extensions` |  |  |  |
| `org.gnome.software` |  |  | `software` |
| `org.kde.dolphin` |  | `configure.*dolphin\|properties.*dolphin` |  |
| `org.kde.falkon\|falkon` |  | `preferences.*falkon` |  |
| `org.kde.kdialog` |  |  |  |
| `org.kde.kwrite` |  | `configure.*kwrite` |  |
| `xfce4-terminal` |  | `terminal preferences` |  |
| `zenity\|qarma` |  |  |  |

## `dolphin_enter_is_enter`

Dolphin dialogs where Enter must stay Enter. 1 rule.

| app | not_app | title | not_title |
|---|---|---|---|
| `dolphin\|org.kde.dolphin` |  | `create new file.*\|edit places entry.*\|file already exists.*\|folder already exists.*` |  |

## `file_open_save_dialogs`

Open and Save dialogs, by title. 1 rule.

| app | not_app | title | not_title |
|---|---|---|---|
| `firefox.*\|librewolf\|waterfox\|xdg-desktop-portal-gnome\|zen.*` |  | `open file\|save as` |  |

## `filemanagers`

File managers. 16 rules.

`caja`, `com.system76.cosmicfiles`, `dde-file-manager`, `dolphin`, `io.elementary.files`, `krusader`, `nautilus`, `nemo`, `org.gnome.nautilus`, `org.kde.dolphin`, `org.kde.krusader`, `pcmanfm`, `pcmanfm-qt`, `peony-qt`, `spacefm`, `thunar`

## `jdownloader`

JDownloader, including the class it reports after an auto-update. 2 rules.

| app | not_app | title | not_title |
|---|---|---|---|
| `.*jdownloader.*` |  |  |  |
| `java-lang-thread` |  | `jdownloader.*` |  |

## `jetbrains`

JetBrains IDEs, excluding the Toolbox app. 1 rule.

| app | not_app | title | not_title |
|---|---|---|---|
| `jetbrains-.*` | `jetbrains-.*toolbox.*` |  |  |

## `remotes`

Remote-desktop and VM clients. Matching one makes the context `remote`, which turns roles off. Remmina's main window, where connections are picked, is not a remote: its title is the app's full name, and its rules exclude it (gaps.md S1). 15 rules.

| app | not_app | title | not_title |
|---|---|---|---|
| `anydesk` |  |  |  |
| `gnome-boxes` |  |  |  |
| `gnome-connections` |  |  |  |
| `nxplayer.bin` |  |  |  |
| `org.gnome.boxes` |  |  |  |
| `org.remmina.remmina` |  |  | `remmina remote desktop client` |
| `qemu` |  |  |  |
| `qemu-system-.*` |  |  |  |
| `remmina` |  |  | `remmina remote desktop client` |
| `spicy` |  |  |  |
| `virt-manager` |  |  |  |
| `virtualbox` |  |  |  |
| `virtualbox machine` |  |  |  |
| `wfica` |  |  |  |
| `xfreerdp` |  |  |  |

## `sigint_preventer`

Terminals whose copy chord sends SIGINT when nothing is selected. 3 rules.

`.*ptyxis.*`, `konsole`, `org.kde.konsole`

## `sublimes`

Sublime Text. 2 rules.

`subl`, `sublime_text`

## `tab_ctrl_alt_pgup`

Apps whose tab keys are Ctrl-Alt-PageUp and Ctrl-Alt-PageDown. 2 rules.

`gedit`, `xed`

## `tab_ctrl_tab`

Apps whose tab keys are Ctrl-Tab and Ctrl-Shift-Tab. 8 rules.

`.*console`, `com.raggesilver.blackbox`, `com.system76.cosmicterm`, `deepin-terminal`, `hyper`, `kgx`, `kitty`, `org.gnome.console.*`

## `terminals`

Terminal emulators. Matching one makes the context `terminal`. 48 rules.

`.*ghostty.*`, `.*ptyxis.*`, `alacritty`, `com.raggesilver.blackbox`, `com.system76.cosmicterm`, `contour`, `cutefish-terminal`, `deepin-terminal`, `dev.warp.warp`, `eterm`, `gnome-terminal`, `gnome-terminal-server`, `guake`, `hyper`, `io.elementary.terminal`, `kgx`, `kinto-gui.py`, `kitty`, `konsole`, `lxterminal`, `mate-terminal`, `mateterminal`, `org.codeberg.dnkl.foot.desktop`, `org.escapefromny.terminal`, `org.gnome.console`, `org.gnome.terminal`, `org.kde.konsole`, `org.kde.yakuake`, `org.wezfurlong.wezterm`, `qterminal`, `roxterm`, `sakura`, `st`, `station`, `tabby`, `terminator`, `terminology`, `termite`, `termius`, `tilda`, `tilix`, `urxvt`, `wave`, `wezterm`, `wezterm-gui`, `xfce4-terminal`, `xterm`, `yakuake`

## `thunderbird_compose_titles`

Title-only group: Thunderbird compose windows. The titles are localized; if none matches, compose windows get the message-list rules. 2 rules.

| app | not_app | title | not_title |
|---|---|---|---|
|  |  | `compose:.*` |  |
|  |  | `write:.*` |  |

## `thunderbirds`

Thunderbird and Betterbird. 4 rules.

`betterbird.*`, `eu.betterbird.betterbird.*`, `org.mozilla.thunderbird.*`, `thunderbird.*`

## `transmissions`

Transmission (GTK, Qt and the newer app id). 3 rules.

`com.transmissionbt.transmission.*`, `transmission-gtk`, `transmission-qt`

## `vscodes`

VS Code and its forks. 5 rules.

`code`, `code - oss`, `code-oss`, `cursor`, `vscodium`
