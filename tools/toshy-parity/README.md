# toshy-parity

The local parity check from keys.md (Test plan, "Local parity check") and
keys-defaults.md (Clean-room process, step 3). On a machine that has a
Toshy config, it loads that config, works out what it does for every
context and Mac shortcut it defines, asks `cabbie test` the same
questions, and prints the places where the two differ.

**The output is private. Never commit it, paste it into an issue or copy
it into a repository.** It names the reference config's rules and quotes
its behavior. Whoever may read Toshy (the inventory author) reads the
report and updates the behavior inventory in their own words; the shipped
defaults are then fixed from the inventory, never from the report. The
tool refuses to write its report inside a git work tree, and the
repository's `.gitignore` covers the suggested file name below.

The script holds no Toshy code or data. Everything it compares comes from
the config and the modules beside it, read at run time.

## Running it

On buildserver, with cabbie built (for example by `just check` into a
scratch `CABBIE_REMOTE_DIR`):

```sh
tools/toshy-parity/toshy-parity \
    --toshy /home/tester/toshy-reference/toshy_config.py \
    --cabbie /path/to/target/debug/cabbie \
    --defaults /path/to/cabbie/defaults \
    --output /somewhere/private/toshy-parity-report.txt
```

- `--toshy` is the config file. Its directory must hold the packages the
  config imports (the keymapper and the config's helper modules); use
  `--reference-root` when they live elsewhere. Default:
  `~/toshy-reference/toshy_config.py`.
- `--cabbie` is the binary to run `cabbie test` with.
- `--defaults` is the tree cabbie should load. It is mounted as the user
  tree of a temporary HOME, so cabbie loads it on top of the shipped tree at
  `/usr/share/escapefromny/keys` (the report warns when that exists).
  Without `--defaults` cabbie loads the trees it normally would.
- `--output` writes the report to a file instead of stdout.

A full run on buildserver takes about a minute. Useful narrowing flags:
`--app CLASS` (only these window classes, plus a generic app),
`--kbtype TYPE`, `--no-env-variants`, `--no-sequences`, `--jobs N`.
`--all-shortcuts` tests every shortcut in every context instead of only
the shortcuts of rules active there. `--toshy-setting NAME=VALUE` loads the
config with one of its own preferences changed; `--setting NAME=VALUE`
runs cabbie with a setting; `--feature-off NAME` turns a feature off on
both sides. Exit status: 0 report written, 1 the config or cabbie's tree
failed to load, 2 a usage error.

## Intentional divergences

The parity exceptions in keys-defaults.md and the inventory README are
filtered by category. `--no-filter ID` (repeatable, or `all`) shows a
category instead; `--show-filtered` lists what was filtered.

| ID | Divergence | How the tool handles it |
|---|---|---|
| D1 | PC keyboards map by label | The reference's Windows keyboard runs as `--kbtype pc` with `pc_layout = position`; off: cabbie's default layout |
| D2 | Virtual devices are not grabbed | Nothing to filter: the tool models one test keyboard per type and never grabbing |
| D3 | Deprecated double-tap helper, commented-out rules | Commented-out rules never run; gaps from the deprecated helper are filtered |
| D4 | `option_chars` defaults to `us` | cabbie runs with `option_chars = off` (the reference default) unless `--setting` sets it |
| D5 | Enter-to-rename also resets on app change | Nothing to filter: no case switches apps between steps |
| D6 | Diagnostics texts are cabbie's own | Gaps cabbie answers from `keymaps/99-diagnostics.toml` or with an effect |
| G10 | Diagnostics are GUI and terminal only | Remote-context gaps on a reference rule that is a diagnostics rule elsewhere (or matches `--diagnostics-rule REGEX`) |
| G11 | `multi_lang` follows keys.md | With `multi_lang` on, gaps where the reference's own result changes with it |

## How it works

- **Loading.** A separate Python process (`python3 -I -B`) runs the config
  with a clean environment: HOME and the XDG directories in a temporary
  directory, no display, Wayland or D-Bus address. Every import from
  outside the standard library is replaced by a stand-in built from the
  module's source without running it (constants keep their values, classes
  start with the literal defaults their constructors assign). The
  keymapper's own config API is replaced by one that records keymaps,
  modmaps and multipurpose modmaps instead of installing them; only its
  key and modifier tables are loaded for real, with bytecode writes off.
  Guards in that process are a best-effort net against the config, or
  something it imports, accidentally writing files, starting programs or
  connecting to the desktop. They are not a security boundary: the config
  is the user's own and trusted, and guards installed by Python code in
  the same process cannot be complete. A call they do not wrap, a
  reference taken before they were installed, or code that reaches the C
  library directly (for example through `ctypes`) is not stopped. What
  they guard, each named in `parity/toshy/sandbox.py`:
  - program starts: subprocess, os's program starts, and
    `_posixsubprocess.fork_exec` and multiprocessing's `spawnv_passfds`,
    so no multiprocessing context starts an interpreter;
  - sockets: connect, bind, and datagrams sent with `sendto` or `sendmsg`
    (a `socketpair` still works); databases; threads;
  - file writes outside the temporary directory (TMPDIR is in it too):
    through `open`, `io.open`, `FileIO` or `os.open` with a write flag
    (which pathlib's writes and `touch` use); through the os functions
    that create, remove, rename, link or change the mode, owner, flags,
    times, size or extended attributes of a path (given by position or by
    keyword), which pathlib's `mkdir`, `unlink`, `rename`, `symlink_to`
    and the like call; and through shutil's copies, `move` and `rmtree`
    (which walks the tree by path, so each removal in it is checked too;
    removing a symlink checks where the link is, not what it names). A
    call given a descriptor instead of a path, or a path relative to one
    (`dir_fd` and the like), cannot be checked and is blocked even inside
    the directory.

  Each guarded os function is guarded under its `posix` name too
  (`posix.open`, `posix.unlink`, `posix.system` and so on), where that is
  the same function. The report counts what they blocked.
- **Contexts.** Apps come from the window-class and title patterns the
  config matches on (one example string per alternative), plus a generic
  app. Each is tried on every keyboard type the config knows; the keyboard
  name carries the type word. Desktop, distro and desktop-version values the
  config compares against are each loaded as an environment variant (a
  smaller set of apps there). Key probes and `multi_lang` twins run for one
  GUI, one terminal and one remote app, and NumLock on for the generic app.
- **Shortcuts.** For each context the rules active there give the
  shortcuts, translated to Mac terms by keys-defaults.md's table (Right Ctrl
  is Cmd; Super is Ctrl in GUI apps and Left Ctrl in terminals; Alt is
  Option; Right Alt is Right Option). Remote contexts use physical keys
  (`keys:`), since roles have no output there. Multitap actions run once
  per tap count; a step that changes the config's state is followed by
  two-step cases.
- **Comparing.** The reference's action is turned into the output tokens
  `cabbie test` prints (docs/cabbie-test.md): chords, `sleep(…)`, text on
  the US layout and Unicode entry as cabbie types them. A case is a gap
  when the tokens differ or only one side holds the modifiers (`bind`).
  Cases the tool cannot follow on one side are counted as "not compared"
  with the reason.

## Tests

`scripts/test-parity-tool.sh` (part of `just check`) runs the unit tests
in `tests/`. Their fixtures are written for the tests: a miniature
keymapper package and config with the same shape, never reference text.
