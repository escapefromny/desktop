# cabbie: live DisplayChords answers Cmd-Option-DELETE for `<Control><Alt>Delete`

Investigated 2026-12-13 on devpc, branch `tester/cabbie-logout` at 673d7f3
(on c98ddb4).

## Verdict

This is **not a bug in cabbie's DisplayChords**. The running daemon is a
build of the code before c98ddb4. Cargo reused a stale `cabbie-core`
library from the shared target dir `/home/tester/build/cabbie-target`, so
the 20:14 "673d7f3 release build" does not contain the ranking change.
The keymap files (`/usr/share/escapefromny/keys`) are current, so
`cabbie test` (forward) is right while DisplayChords (reverse ranking,
compiled code) still ranks the old way.

No code change, no commit, and so no gate run.

## Evidence

1. **The live daemon is the installed binary.** `cabbie.service` runs
   `/usr/local/bin/cabbie serve` (PID 1169622, started 20:14:28). The bus
   name's owner and `/proc/1169622/exe` point to that binary. There is no
   second daemon.
2. **The installed binary is byte-identical to a clean release build of
   7bd34ac** (before c98ddb4), not of 673d7f3:

   | build (clean target dir, `cargo build --release --locked -p cabbie`) | sha256 |
   |---|---|
   | `/usr/local/bin/cabbie` (and `cabbie-target/release/cabbie`) | `9f205c3b…4a782a90` |
   | 7bd34ac (git archive) | `9f205c3b…4a782a90` |
   | c98ddb4 (git archive) | `0e726867…d287c5b9ec` |
   | 673d7f3 (this worktree, two separate target dirs) | `0e726867…d287c5b9ec` |

   Release builds are deterministic here and don't depend on the source
   or target path (workspace paths are embedded relative). The only
   difference is `.text`, about 4 KB smaller; `.rodata` is identical.
   673d7f3 changes no non-test code over c98ddb4, so their binaries match.
3. **The pre-fix code gives exactly the live answers.** The same probe
   ran against the installed tree on both trees, with gnome/ubuntu/50 and
   an Apple keyboard. It called `display_chords` with `<Control><Alt>Delete`,
   `<Super>l`, `<Primary>q` and `<Control><Shift>q` for Nautilus and
   TextEditor:
   - 7bd34ac: `["Cmd-Option-DELETE", "Cmd-Ctrl-Q", "", ""]`. This is the
     same as live `busctl`. Shift-Cmd-Q has `general_remap: true` and ranks
     after Cmd-Option-DELETE (Defaults).
   - 673d7f3: Cmd-Shift-Q comes first, with `general_remap: false`,
     `source: Keymap(131)` ("Ubuntu (any desktop) (GUI apps only)"). This
     holds for desktop_version 49 and 50, keyboards "test keyboard",
     "Keychron Keychron K3", "Asus Keyboard", no keyboard and kbtype None,
     numlock None/off/on, and an empty or Nautilus live focus.
4. **The stale-build mechanism shows in the target dir.** In
   `cabbie-target/release/build/` (cargo's new per-unit layout),
   `cabbie-core/947266c0d4c8c8b9` and `cabbie-config/*` were compiled at
   15:25:30–31 and never again. Only `cabbie/252b132ff88934d9` (the bin
   crate) was rebuilt and relinked at 20:13:54–20:14:18. The worktree's
   c98ddb4 sources (`condition.rs`, `rank.rs`, `search.rs`) have mtime
   = ctime = 15:24:51. That is *older* than the 15:25:30 fingerprint, so
   cargo's mtime check counted cabbie-core as fresh. Cargo hashes a
   workspace member's unit by its path relative to the workspace root.
   So another checkout of the same workspace that shares
   `CARGO_TARGET_DIR` uses the *same* unit directory. Something compiled
   pre-fix cabbie-core sources into that target dir at 15:25:30. The
   cabbie-core and cabbie-config sources are identical in 7bd34ac and in
   the main checkout's `master` (0e9fc41). The ctime shows the worktree
   already held the fix at 15:24:51, so it must have been another tree:
   the main checkout or a copy under `/home/tester/build/`. I could not
   tell which, because no shell history mentions `cabbie-target`.
5. **Reproduced end to end.** I did a clean release build of a 7bd34ac
   export into a fresh target dir. Then I built a 673d7f3 export with all
   mtimes set to 15:24:51 and one bin-crate file touched, into the same
   target dir. Only `cabbie` recompiled, and the result was
   `9f205c3b…`, the installed hash exactly.

## What I ruled out

- **Desktop, distro or version context:** the daemon reports gnome /
  ubuntu / 50. Version 49 (the tests) and 50 give the same answer on
  673d7f3, and no shipped keymap with a version gate touches Q or
  Delete.
- **Ranking against another context:** the scratch engine focuses the
  app named in the call. The live focus (empty) only changes
  `app_change` state resets, and neither shipped state (`enter_rename`,
  `deadkey`) affects these chords.
- **The gate as "deliberate":** on 673d7f3 the Ubuntu keymap's `when`
  (`distro = "ubuntu"`) gives `names_environment() == true`. The running
  binary simply has no such check.
- **Caching:** DisplayChords keeps no cache. Each call copies `Live` and
  searches. `keymap_generation` is 1 (one observation since the restart).
- **A second Ctrl-Alt-Delete producer:** there are only two, Cmd-Shift-Q
  (Ubuntu keymap) and Cmd-Option-DELETE (role defaults). No user config
  exists (`~/.config/escapefromny/` is empty, no `runtime.toml`), and
  `/usr/share/escapefromny/keys` is identical to `defaults/`.

## What to do (not done: no install was allowed)

- Install a correct build. A clean release build of 673d7f3 is at
  `/home/tester/build/cabbie-logout-reltarget/release/cabbie`
  (sha256 `0e726867f063e6572dcb249cdcbf8eb8c214aeee962a520479b9a8d287c5b9ec`):

  `CABBIE_BIN=/home/tester/build/cabbie-logout-reltarget/release/cabbie sh install/install.sh install && systemctl --user restart cabbie.service`

  After that, `DisplayChords … '<Control><Alt>Delete'` should answer
  `"Cmd-Shift-Q"`.
- Don't share one `CARGO_TARGET_DIR` between different checkouts or
  copies of the cabbie workspace, and give each its own target dir. If a
  shared one has been used, `cargo clean -p cabbie-core -p cabbie-config`
  (or a fresh dir) before a build that will be installed. Copies made with
  `rsync -a` / Syncthing keep old mtimes, which makes this more likely.
- A cheap guard is worth considering: before installing, compare
  `sha256sum` with a fresh build in a throwaway target dir. Or have
  `install.sh` record the source commit and print it. I made neither
  change because the job was scoped to a DisplayChords bug.
