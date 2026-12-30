# efny-dock memory audit

2026-12-30, `crates/dock` at 0bbc15b, gpui fork at 9c320c7. Investigation only: nothing was changed.

**Since then:** findings 1 and 2 are fixed (66ce502, 960bb58): the live dock took 53 of anonymous memory just after login.
Finding 3 is in `todo.md`. Finding 4 is fixed in a pull request to gpui, zed-industries/gpui#1287.

Machine: aarch64, 20 cores, glibc 2.43, NVIDIA 620.73.04, GNOME 50.1 Wayland. Sizes are MiB unless marked.

## Verdict

**Is there a leak? Yes, one, and it is negligible:** gpui loses 232 bytes for every popup window (about 435 for a menu).
Nothing found explains a large footprint by growing without limit.

**The dock's size is mostly there from the start.** A fresh private dock has 128 of anonymous memory; the live one had
133 after an hour, and did not move over the next 18 minutes. About half is empty malloc arenas.

**One thing can grow it a lot, up to a limit:** the icon caches count icons, not bytes. At scale 2 they took a dock
from 136 to 666 before levelling off.

Where the live dock's memory is (pid 3651437, 1 h 24 min up, RSS 380):

| Kind | MiB | Note |
|---|---|---|
| malloc arenas | 72 | 36 arenas, 2 each, all resident as huge pages |
| main heap (brk) | 25 | |
| other anonymous | 22 | large allocations, stacks |
| private pages of mapped files | 13.5 | relocations and data of the driver, LLVM and so on |
| file-backed, resident | 131 | mostly libraries shared with other programs; whole file mapping PSS is 36-43 |
| GPU/shared (`RssShmem`) | 108 | driver mappings; `nvidia-smi` says 103 |

## Findings, ranked

### 1. Empty malloc arenas: about 66, in every dock. MEASURED

- **Where:** `crates/dock/src/main.rs:17` sets no limit; `crates/menubar/src/thrift.rs` does for the menu bar.
- **What:** glibc gives most threads their own arena. gpui starts one worker per core
  (`gpui_platform_linux/src/linux/dispatcher.rs:34`), so there are 38 threads and 35-38 arenas. Each is backed by a
  2 MiB huge page, resident at once however little is used.
- **Growth:** none; paid at start. It scales with the number of cores.
- **Evidence:** idle, anonymous 128.0 by default and 61.8 with `MALLOC_ARENA_MAX=2` (PSS 154 and 88). After menus, grids,
  folders and carries: 134.0 against 68.0 and 66.8. Bytes in use are the same at start (45.0); free memory held by
  malloc drops from 75 to 5-7. This is not a leak.
- **Direction:** do what `thrift.rs` does. The effect on speed was not measured.

### 2. Icon caches are limited by count, not bytes: up to about 530 at scale 2. MEASURED

- **Where:** `crates/dock/src/art/icons.rs:19` (`CACHE = 1500`), evicted only by count in `art/cache.rs:38`. There are two:
  the tile reader's (`model/tile.rs:59`) and the page thread's (`link/pages.rs:157`).
- **What:** decoded pictures of icons and thumbnails no longer shown, including those for old paths and old scales.
  A tile icon is 128 px square times the scale (64 KiB at 1, 256 KiB at 2), a grid icon 80 px (25 and 100 KiB).
- **Trigger:** new file paths. In practice this is looking through folders of pictures in a stack: the host sends up to
  200 thumbnails a folder, so about eight new folders fill the page cache. The tile cache fills far more slowly in
  real use (app icons, and three pictures per pile), so its full size is a worst case.
- **Bound:** at scale 2, 375 for tiles plus 146 for pages. Nothing is given back until 1500 newer icons arrive.
- **Evidence (anonymous memory):**

| Workload | Scale | Before | Plateau |
|---|---|---|---|
| Browsing new 200-picture folders (page cache) | 1 | 132 | 179 |
| Same | 2 | 137 | 310 |
| 20 new icon paths a cycle on tiles and stacks (both caches) | 1 | 134 | 269 |
| Same | 2 | 136 | 666 |

  Rewriting the same files (240 cycles) stays flat, so replaced icons are freed.
- **GPU side:** while the caches hold the pictures, the dock window's atlas keeps up to 64 of unused tiles
  (`gpui/src/window.rs`, `MAX_INACTIVE_IMAGE_ATLAS_BYTES`). GPU memory went from 60 to a peak of 157, then 125.
- **Direction:** limit by bytes, as `UNNAMED_BYTES` in `model/dock.rs` already does for pages.

### 3. Every stack's page is kept fully drawn while closed: about 33 for a 1000-item grid. MEASURED

- **Where:** `crates/dock/src/model/dock.rs:51` (`pages`), made by `art/page.rs` `prepare`.
- **What:** all item labels as bitmaps, plus icons, for each stack on the dock, whether or not it is ever opened.
- **Bound:** per stack, 1000 items: about 35 KiB an item at scale 2 for text, plus up to 200 thumbnails (20). Freed when
  the stack leaves the dock.
- **Evidence:** at scale 2, bytes in use are 50.5 with a 40-item grid and 83.3 with 1000 items (the same 20 icons).
- **Direction:** draw labels when the stack opens, or only the rows in view.

### 4. gpui leaks a Wayland object per window: 232 bytes. MEASURED and PROVEN BY CODE

- **Where:** `gpui_platform_linux/src/linux/wayland/window.rs:872` creates a `wp_fractional_scale_v1` and drops the
  handle; `Drop for WaylandWindow` (line 783) destroys the other objects but not this one.
- **Trigger:** every menu, stack view and carried tile. Growth is linear: 1000 popups are about 0.2 MiB.
- **Evidence:** tracing surviving allocations gave exactly 80 sets for 80 fans, 40 for 40 grids and 40 for 40 carries,
  spread evenly over each run.
- **Menus lose about 200 bytes more:** 39 of 40 also left a `wl_surface.frame` callback. The likely cause is a callback
  still pending when the surface is destroyed (`window.rs:2100`); that cause is SUSPECTED.
- **SUSPECTED:** the compositor keeps its half of each object until the dock exits. To settle it, count
  `wp_fractional_scale_v1` in a `WAYLAND_DEBUG=1` log and compare a private shell's heap after 1000 popups.
- **Direction:** keep the handle and destroy it before the surface, in the gpui fork.

## Measurements

Bytes in use come from `mallinfo2` with glibc's per-thread caches off, which removes most noise. "Growth" is from the
end of a 15-cycle warm-up. Every cycle listed was confirmed (popup opened and closed, or the expected message came
back), except that idle, sweep, reload, paths, size, scale and faces have no per-action check of their own.

| Action | Cycles | Anonymous, first to last | Growth in bytes in use |
|---|---|---|---|
| Idle, 80 s | 240 | 127.4 to 127.4 | 0 |
| Magnification sweep | 100 | 131.4 to 131.4 | 0 (varies by 5 KiB) |
| Menu | 160 | 135.2 to 137.2 | 576 KiB; 7 KiB in the last 40 |
| Fan | 160 | 134.0 to 136.0 | 367 KiB; 61 KiB in the last 40 |
| Grid | 48 | 137.0 to 137.0 | 305 KiB, slowing |
| Grid with two folders inside | 32 | 136.3 to 136.3 | 217 KiB, slowing |
| Carry, dropped and cancelled in turn | 48 | 130.5 to 132.5 | 281 KiB, slowing |
| New stack pages, then open | 48 | 135.1 to 137.1 | 354 KiB, slowing |
| File dragged out of a grid | 60 | 131.6 to 131.6 | not measured |
| Icon size and magnification | 200 | 133.4 to 133.4 | not measured |
| Scale 1 to 1.75 | 60 | 142.4 to 142.6 | not measured |
| Pile faces | 200 | 130.2 to 133.3, flat from cycle 80 | not measured |

- **The remaining popup growth is mainly the NVIDIA driver's.** The tracer puts most of it in `libnvidia-eglcore`,
  under command recording. Over 80 fans those blocks arrived 52, 36, 6, 6 by quarter, so they are levelling off. Fans
  were still gaining 1-2 KiB an open at 160, so a true plateau is likely but not shown.
- **2 MiB steps in anonymous memory** are single huge pages at the top of the main heap.
- **Threads and files** did not grow (38 and 81-82).

**The live 586 peak was put down to open popups, but most of it comes at start:** after the fixes the live dock peaked at
504 within 90 seconds of login. A private dock peaks at 377 at start, and at 478 with fans and grids open
on a 1920x1200 screen; the live screen is larger.

### To repeat

The harness is not in this repository; this is a record of what was run, with it in `$B`. Each run is a private headless shell that cleans up after itself.

```sh
B=~/.cache/efny-dock-memory
# from this worktree
CARGO_TARGET_DIR=$B/target-stock CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=none \
  cargo build --release --locked -p efny-dock
cd $B/harness        # NAME:PHASES:CYCLES:SAMPLE_EVERY[:VAR=VALUE...]; results in $B/out/NAME
I="PROBE_PRELOAD=$B/bin/minfo.so"; T="$I:PROBE_TUNABLES=glibc.malloc.tcache_count=0"
./batch.sh "arena-def:idle:2:2" "arena-two:idle:2:2:PROBE_ARENA=2"                                       # finding 1
./batch.sh "b1:browse:30:6:${I}" "b2:browse:16:4:${I}:PROBE_SCALE=2" \
           "p1:paths:200:20" "p2:paths:190:19:${I}:PROBE_SCALE=2"                                       # finding 2
./batch.sh "g40:idle:2:2:${I}:PROBE_SCALE=2" "g1000:idle:2:2:${I}:PROBE_SCALE=2:PROBE_GRID=1000"        # finding 3
./batch.sh "v:fan:80:80:PROBE_PRELOAD=$B/bin/live.so"; python3 $B/bin/linear.py $B/out/v 80             # finding 4
./batch.sh "m:menu:160:20:${T}" "f:fan:160:20:${T}" "g:grid:48:8:${T}" "d:folder:32:8:${T}" \
           "c:carry:48:8:${T}" "n:names:48:8:${T}" "i:idle:240:40:${T}" "s:sweep:100:20:${T}"           # table
./batch.sh "drag:drag:60:10:PROBE_ITEM=942,483" "size:size:200:40" "scale:scale:60:10" \
           "faces:faces:200:40" "reload:reload:240:40"
python3 $B/bin/smaps.py PID     # memory by kind, read-only
```

In zsh, write `${I}:`, not `$I:`, or `:P` is taken as a modifier and the settings are silently lost.

## Checked and clean

- **gpui images:** the dock never calls `drop_image`, but this fork evicts a picture once nothing holds it.
- **gpui windows:** renderer, atlas, listeners and views go with the popup. No reference cycle found in `ui/`.
- **gpui task timings:** kept only when tracing is on.
- **Dock queues, logs, menus, carry state, fonts:** all limited or cleared. There is no desktop-font watcher; the font is
  looked up once.
- **Host side, by reading only:** session, supervisor, pipes, timers, stacks, trash, recent apps, overview and drag code
  release their signals, timers and per-run state on restart and on `destroy()`.

## Not checked

- **Restarting the dock under the real extension.** The host result is from code alone.
- **A real scale-2 monitor.** The dock was told scale 2, so its pictures were real scale-2 pictures, but the private
  screen was at scale 1 and window buffers were smaller than in live use.
- **Other GPUs,** and use over days. The live dock was only read, over 18 minutes of uncontrolled use.
- **What fills the 45 in use at start.** Part is fonts: the dock, usvg and gpui each keep an index. Not sized.
- **Two runs were discarded:** the first `folder` run (the dock window was not in place, so clicks missed; fixed and
  repeated) and one arena run in which no popup opened (cause unknown; repeated without trouble).
