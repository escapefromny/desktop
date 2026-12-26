# Plan: one code repo, one data repo, and data updates

Status: approved (signing and CI logistics deferred to release prep)
Owner: Brandon Sneed
Date: 2026-12-08

## Objective

EscapeFromNY is one product: menu bar, borders, Mac keys (cabbie) and the
dock. A user installs all of it and turns off what
they do not want. The source should match: all code in one repository
with one version, and the per-app data that grows on its own schedule
(curated menus, border configs, cabbie keymaps) in a second repository
whose fixes reach users without a code release.

## Why

- Five repositories for one product means five branch sets for every
  change that crosses them. Phase 2's C1 (cabbie DisplayChords, snake
  cache, extension wire field) had to be coordinated by hand across two
  loops.
- keys.md already says EscapeFromNY ships as one package with per-part
  toggles.
- Per-app data changes far more often than code, and is the natural place
  for outside contributions ("a menu for Obsidian", "a keymap fix for
  Ghostty").

## The two repositories

Home: the GitHub organization https://github.com/escapefromny (empty as
of this plan).

### escapefromny/escapefromny: code (one version)

```
Cargo.toml          one Cargo workspace
crates/snake/       the daemon: menus, borders, dock services, data updates,
                    the extension watchdog
crates/cabbie*/     cabbie's crates (separate binary and process)
extension/          the GNOME Shell side (TypeScript)
install/            one installer: everything on, toggles in Settings
docs/               plans, specs, loop records (today's meta repo)
```

- snake is the EscapeFromNY daemon. The extension is his hands in the
  shell, cabbie his homie.
- cabbie stays a separate process: it grabs the keyboards, so a fault in
  snake must never take typing down with it.
- One product version for everything (cabbie's 0.1.x line folds in),
  under the versioning rules in Brandon's preferences.
- tokio stays in snake (Brandon's ruling); nothing new uses it.

### escapefromny/configs: data

```
menus/      curated menus (format 2 and later)
borders/    border configs
keys/       cabbie's defaults: groups.toml, settings.toml, keymaps/, modmaps/
manifest    data release metadata (see Updates)
```

- Moves here from today's `configs` repo and cabbie's `defaults/`.
- Every data format carries a format version; snake and cabbie declare
  which versions they read.
- CI runs the released validators on every change: `cabbie check` for
  keys, and a new `snake check` for menus and borders.
- Releases are tagged, dated archives, signed (see Updates).

## Data updates

snake checks for a newer data release and installs it, so fixed menus and
keymaps arrive without a code release. This data is not harmless: a menu
item can `exec` and a keymap can type `text` into the focused window, so
the update path is built like a software updater.

1. Signed releases only. snake downloads tagged release archives from the
   configs repo's GitHub releases, never a branch. Each archive is signed
   (minisign or an SSH signature); the public key is compiled into snake.
   No valid signature, no update.
2. Format gate. The release manifest lists the format versions it
   contains; snake takes only releases its installed code and cabbie can
   read.
3. Validate before use. snake runs the same checks as `cabbie check` and
   `snake check` in process on the download, swaps it in atomically,
   keeps the last known good copy, and rolls back if snake or cabbie
   fails to load it.
4. No arbitrary commands in shared data (proposed). Today the only
   `exec` in a shipped menu is Chrome's "About Google Chrome", which runs
   `google-chrome chrome://settings/help`; every legitimate case so far is
   "open this app with these arguments". So the configs repo's menu
   format replaces `exec` with `launch`: arguments passed to the matched
   app's own executable (from its `.desktop` file), with no shell and no
   other binary. Full `exec` stays available only in the user's own files
   under `~/.config/escapefromny/`. cabbie's `text` macros in shared
   keymaps get the same scrutiny (none in terminal contexts, where typed
   text runs as a command). A stolen signing key then cannot become a
   remote shell.
   Enforced twice: the configs repo's CI rejects `exec` and terminal
   `text` macros on every pull request (the validators treat them as
   errors in shared data), and snake and cabbie refuse them when loading
   downloaded or shipped data, whatever CI said. CI catches mistakes at
   review time; the runtime check is the guarantee, because a compromised
   key or CI could skip CI.
5. Precedence: the user's own files in `~/.config/escapefromny/`, then
   downloaded data in `~/.local/share/escapefromny/data/`, then the
   snapshot the package installs in `/usr/share/escapefromny/` (which also
   closes phase 1's gap: nothing installs it yet). Nothing writes
   `/usr/share` at runtime.
6. Manners: at most one check a day, at startup or later, with ETags; a
   setting turns it off; no telemetry and nothing sent beyond the request.
7. Who: snake fetches, verifies, installs and then tells cabbie to reload
   (cabbie already has a reload path). No networking in cabbie. The HTTP
   client is blocking (`ureq`) on its own thread.

## Settings and the extension watchdog

Decided 2026-12-08 (Brandon): no separate settings app.

- All settings live in the extension's preferences (menu bar, borders,
  Mac keys, dock, data updates), each part with its on/off switch.
- An "EscapeFromNY Settings" launcher in the app grid opens them
  (`gnome-extensions prefs snake@escapefromny`), so people coming from a
  Mac find settings where they look for an app. To verify: whether GNOME
  opens prefs for an extension in ERROR or OUT_OF_DATE state.
- snake watches the extension through `org.gnome.Shell.Extensions` and,
  when it is in ERROR or OUT_OF_DATE, posts a desktop notification
  ("EscapeFromNY's menu bar didn't load on this GNOME version") with
  actions: Check for update (opens what installed us: Software Updater
  for the package, the Extensions app for extensions.gnome.org; snake
  never replaces code itself), Turn off Mac keys (cabbie's SetEnabled),
  and Details (the log).
- shell-version lists only GNOME versions tested against. New GNOME
  releases are tested at their .rc and the metadata bump is ready by
  release day.
- If preferences outgrow the extension later, moving them to a Rust app
  is not a rewrite: everything underneath is GSettings and D-Bus.

## Work items

- R1: create the two repositories in the org, public (Brandon, 2026-12-08:
  all EscapeFromNY repositories are public).
- R0: publishing scrub before the first push, history included: machine
  names, paths in home directories, and anything private in the loop
  records and reviews. Decide per item: keep,
  generalize, or rewrite out of history with filter-repo.
- R2: history-preserving merge of daemon, extension, cabbie and the meta
  repo into escapefromny/escapefromny with `git filter-repo
  --to-subdirectory-filter` per repo, then one Cargo workspace. Only after
  the open loops land and Brandon has decided what merges, so no branch in
  flight has to be replayed across the move.
- R3: configs repo from today's configs plus cabbie's `defaults/`, with
  history; format versions in every file type; CI with the validators.
- R4: `snake check` for menus and borders.
- R5: one installer for everything; the package installs the data
  snapshot.
- U1: signing setup and release process for the configs repo.
- U2: snake's updater (steps 1 to 7 above), exhaustively tested against a
  local fake release server, including bad signatures, wrong formats,
  partial downloads and rollback.
- W1: snake's extension watchdog and its notification actions.
- W2: the app grid launcher for the extension's preferences, and the
  ERROR/OUT_OF_DATE prefs check.

## Open questions

- Who holds the data signing key, and where. With public repos, forks'
  pull requests never see secrets, but a key in Actions still signs
  whatever main's workflow builds. Options: Brandon signs releases
  locally (hardware key), or a tag-triggered workflow in a protected
  environment that needs his approval, with an offline key for rotation.
- Rule 4: `launch` in place of `exec` in shared data, and the `text`-in-terminals rule.
- Data release cadence: on every merge to main, or batched.
