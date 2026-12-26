# Plan: pixel-exact rounded corners at fractional scales

Status: approved (Brandon, 2026-12-17)
Owner: Brandon Sneed
Base: monorepo `main` @ 4b5acaa
Spike: devpc `/home/tester/work/build/rc-spike` @ 5377f71 (harness, effect,
results in its README)
Date: 2026-12-17

## Objective

Windows with EscapeFromNY rounded corners look exactly as sharp at
fractional scales (125%, 133%, 150%, …) as windows without them. A window
painted at its normal size and position must be byte-identical to the same
window with no effect, everywhere except the clipped corners.

## Why

- At 133% on devpc, every window that gets rounded corners is visibly soft.
  Brandon found it in Claude Desktop; libadwaita apps looked sharp only
  because `skip-libadwaita` keeps the effect off them.
- Cause: our effects are `Shell.GLSLEffect`, a `ClutterOffscreenEffect`. In
  Mutter 50.1 (`clutter-offscreen-effect.c`) the offscreen texture is sized at
  `ceilf(resource_scale)` (2x at 133%) and painted back scaled by
  `1 / ceilf(...)` with LINEAR filtering. The window's own fractional buffer is
  resampled twice. This is upstream behaviour, not a bug in our shader; KDE's
  rounded-corners plugin has the same problem.
- The spike proved the fix in GJS: render into our own texture at the real
  scale, offset by the window's device-pixel phase, and paint it back 1:1
  with NEAREST filtering.

| At 133%, test window interior | Differing px | Sharpness |
|---|---|---|
| No effect | — | 19.44 |
| `Shell.GLSLEffect` (shipping path) | 36% | 15.78 |
| Exact scale, no phase match | 18% | 18.67 |
| Exact scale + phase match | **0** | 19.44 |
| … + rounding shader, r=30 | **0** (corners clipped, antialiased) | 19.44 |

JS cost of the effect's paint: p50 0.18 ms, p95 0.31 ms per window per frame.

## Design

One effect replaces `RoundedCornersEffect` for every paint of a window; there
is no second path.

### `ExactScaleRoundedEffect` (`Clutter.Effect`)

Per paint, in `vfunc_paint(node, paintContext, flags)`:

1. `BYPASS_EFFECT` flag: add a plain `Clutter.ActorNode` and return.
2. Read the paint target from `paintContext.get_framebuffer()`: modelview,
   projection and viewport. (Probed in the spike: readable from GJS, and a
   scaled `Clutter.Clone` shows its own transform there.) Project the actor's
   local rect `(0,0)-(w,h)` to device pixels, as Mutter's
   `meta_actor_painting_untransformed` does.
3. Pick the mode:
   - **Exact**: axis-aligned, no skew, and the device size per logical px
     `k` is the same on both axes. Texture size `ceil(w·k + phase)`, where
     `phase` is the fractional part of the device origin. Content is drawn
     with modelview `scale(k)·translate(phase)`. The copy back uses
     `translate(-phase)·scale(1/k)` with NEAREST. Because `k` and `phase`
     come from the actual target, a window on a 100% monitor next to a 133%
     one gets the right values for each view.
   - **Transformed** (overview thumbnails, open/close/minimize animations,
     workspace switch, clones, rotation): texture at the window's monitor
     scale with phase 0, copied back with `LINEAR_MIPMAP_LINEAR` / `LINEAR`.
     That's the quality the overview gets today from `LinearFilterEffect`.
4. Content: a `Clutter.LayerNode` to our offscreen with a `Clutter.ActorNode`
   child. The copy back: a `Clutter.TransformNode` and a `Clutter.PipelineNode`
   with the rounding snippet, then `add_rectangle(0, 0, texW, texH)`. Pipeline
   colour comes from paint opacity, via `Cogl.Color.init_from_4f` (the props
   constructor yields zeros).
5. Cache: keep the texture and offscreen while their size doesn't change. If
   the flags lack `ACTOR_DIRTY` and the mode, `k` and `phase` match the last
   render, skip the layer node and copy the cached texture back, as
   `ClutterOffscreenEffect` does.

### Shader

`rounded_corners.frag` drops `pixelStep` and recovers actor-local logical
coordinates as `p = (texcoord · texSize - phase) / k`. All shape uniforms
(bounds, radius, border, padding) are in logical px, with no scale factor.
Edge antialiasing stays at ±0.5 logical px.

### Scale factor bug (fixed by this change)

`windowScaleFactor()` returns the monitor scale unless
`org.gnome.mutter experimental-features` contains `scale-monitor-framebuffer`.
On devpc (GNOME 50.1, Ubuntu) that key reads `[]` inside the shell, yet the
stage is in logical layout mode (harness: 1920x1200 logical on a 2560x1600
monitor). So at 133% today, radius, border width and padding are multiplied by
1.333 in the shader's logical space, and corners come out bigger than
configured. Replace the experimental-features check by asking the monitor
manager / stage for the layout mode. The new shader needs no scale factor at
all. The shadow actor's CSS sizing (`updateShadowActorStyle`,
`computeShadowActorOffset`, the overview and workspace-switch patches) gets
the same corrected factor.

## Work items

- W1 Paint math, pure. Project the rect, pick the mode, compute `k` /
  `phase` / texture size, and build the content and copy-back matrices as
  plain functions of (modelview, projection, viewport, w, h). No GI imports,
  so they unit-test under node.
- W2 `ExactScaleRoundedEffect`. Built on W1, with the pipeline, snippet,
  uniforms, cache and bypass described above. Replaces
  `effect/rounded_corners_effect.ts`; same `updateUniforms` call shape minus
  the scale factor.
- W3 Shader. `pixelStep` becomes `texSize`/`phase`/`scale` as above.
- W4 Scale factor. Layout-mode detection replaces the experimental-features
  check; drop the factor from the shader uniforms; correct the shadow sizing
  callers.
- W5 Overview and X11. Decide whether `LinearFilterEffect` is still needed
  once overview paints go through the effect's transformed mode, and remove
  it if not. X11 windows: the effect goes on `firstChild` as today; check
  that the phase is taken from the painted child.
- W6 Harness in repo. Move the spike harness into
  `extension/tests/fractional/`: headless shell, private session bus, fake
  system bus, isolated XDG dirs, abort if the real dconf changes, GVariant-
  escaped Eval. Add a `just test-fractional` recipe that runs it on a Linux
  host.
- W7 Remove `ClipShadowEffect`? No: it clips the soft shadow, where
  resampling isn't visible. Out of scope; it stays.

## Tests

### Unit (node, on mymacbook)

- W1 math: identity paint at scales 1, 1.25, 4/3, 1.5, 2 for many origins.
  Mode exact, phase in [0, 1), texture size = `ceil(w·k + phase)`, copy-back
  maps texel i to device `floor(origin) + i`. Scaled clone (0.5): mode
  transformed. Rotation and skew: transformed. Non-uniform scale:
  transformed. Two views with different scales: each view's own `k`.
- Layout-mode detection: logical versus physical inputs.
- Uniform computation: logical px only; border and padding offsets.

### Integration (harness, devpc)

Pixel diffs against the same window with the effect disabled, at 125%,
133% and 150%:

| Case | Pass |
|---|---|
| Window at rest, 9 positions covering every phase | 0 differing px outside the corner boxes |
| Corners at r=12 and r=30, circular and squircle | Clipped and antialiased; radius equals the configured logical px (measured) |
| Border on, inner and outer | Border width equals the configured logical px |
| Scaled clone (0.5) | Renders, no garbage; within a small tolerance of an unrounded clone outside the corners |
| Overview open | Thumbnails rounded; no visible regression against today (screenshot pair for Brandon) |
| Open/close animation frames | No flicker or garbage across mode switches |
| Two virtual monitors, 100% and 133%, window spanning both | Each side passes the at-rest check for its own scale |
| Opacity 0.5 | Matches the unrounded window at 0.5 outside the corners |
| Perf | Effect paint p95 under 0.5 ms per window |

### Live test (Brandon, after install)

- Claude Desktop at 133% looks as sharp as Settings.
- Corners look the same size as before at 100% and 200%, and smaller than
  before at 133% (the W4 fix). Confirm that's wanted, or retune the radius.
- Overview, workspace switch, minimize and restore look right.

## Out of scope

- Upstream Mutter changes: offscreen effect at the real scale, or exposing
  `meta_shaped_texture_set_snippet` for a zero-copy shader. Worth an MR later;
  not needed for this.
- Turning the effect on for libadwaita and libhandy apps (`skip-*` prefs stay
  as they are).

## Risks

- `ClutterPaintContext.get_stage_view` isn't introspectable, which is why
  `k` comes from the framebuffer transform. If a future Mutter paints windows
  through an intermediate offscreen, the projection still gives the right
  answer, but the harness must catch it.
- JS paint cost is per window per frame. With many windows open in the
  overview it adds up; the cache (step 5) is what keeps it down.

## Deviations

Found while implementing (branch `tester/rc-exact-scale`); each is the
conservative choice.

- **Exact-mode content uses the target's own matrices.** Instead of an
  orthographic projection with modelview `scale(k)·translate(phase)`, the
  offscreen gets the paint target's projection and modelview and the
  target's viewport shifted by `-floor(origin)` (`contentViewport`). It
  rasterizes the same pixels (in the harness the two forms differed only
  on windows Mutter resamples, by a few levels, and this one matched) and
  keeps Mutter's own "painting untransformed" check true inside the
  offscreen, so the window texture is sampled exactly as on screen. The
  transformed mode uses the orthographic form as planned.
- **Exact mode also requires `k` to be a stage view scale.** A 0.5 clone at
  133% has `k` = 0.667, uniform and axis-aligned; it is transformed, not
  exact. A clone whose `k` happens to equal a view scale is treated as
  exact, which is correct for its pixels. Each axis may be off the view
  scale by one device px over the viewport: Clutter rounds a view's
  viewport (a 1000 logical px tall stage is 1333 px at 4/3, not
  1333.33), and GL truncates a screenshot's. The exact plan then follows
  the raster GL really draws (`rasterViewport`, and the measured per-axis
  `scale` where it is more than float noise, 1e-6, off the view's).
- **Transformed texture scale** is `actor.get_resource_scale()` (Mutter's
  ceil of the monitor scale), not the fractional monitor scale: a
  minified paint loses nothing by rendering at least as large, and it is
  what the window's own buffer is sized for.
- **`updateUniforms` keeps a unit factor.** Shape uniforms are in actor
  units, which are logical px in logical layout but device px in physical
  layout. The factor is 1 in logical layout (every case the plan
  describes) and the monitor scale in physical layout, which Mutter 50
  still supports (`layout-mode` 2 through DisplayConfig). Without it,
  physical layout at 200% would get half-size corners.
- **Layout detection.** Mutter 50 does not know the
  `scale-monitor-framebuffer` experimental feature at all (it logs "Unknown
  experimental feature"). Logical layout is detected from the stage views:
  any view scale other than 1 means logical layout; all views at 1 means
  physical (or 100%, where the unit is the monitor scale, 1, either way).
- **Radius 0** no longer yields NaN uniforms (guarded division).
- **Cache** is a small LRU per effect (`texture_cache.ts`): 3 slots keyed
  by mode, `k` and allocated size, each with its own texture, framebuffer,
  pipeline and last rendered plan. A window spanning two monitors plus a
  clone in the same frame uses three slots and allocates nothing after the
  first frame. Clutter flags the actor dirty only on its first paint after a
  content change, so a dirty paint forgets every slot's content
  (`reuseForPaint`): the window's other paints that frame redraw instead of
  copying back stale content. The harness checks it with a window spanning
  133% + 100% plus a 0.5 clone, warm in all three slots, whose text
  changes: the frame after has 3 paints, 1 flagged dirty, and all 3 draw;
  each view's own pixels then match the effect off (133%: 0 px inside the
  outermost ring; 100%, a resampled buffer: 1 px, 1 level; clone: mean 6.0)
  and a forced full redraw (0 px everywhere). Before this, the other 2
  paints copied back the old text: the 100% side differed in 12145 px (up
  to 191 levels) and the clone did not change at all. A dirty paint that
  ends up painting plainly (bypass, no plan, a failed allocation) still
  forgets every slot (`invalidateIfDirty`, at the top of the paint). Freed
  textures wait for JS garbage collection, which GPU memory doesn't
  trigger, so there is no hard bound between collections (a 100-step
  resize at 150% peaked at +110 MiB GPU before a collection, +16 after);
  four or more paints at different scales per frame evict and reallocate
  on every paint. Exact-mode allocations round up to 64 texels so most
  interactive-resize steps reuse the texture. The copy back covers only the
  plan's texels and samples them NEAREST at texel centres, so exact mode
  stays pixel-exact. Transformed allocations are exact, because LINEAR would
  read past the used region. An evicted or released slot is only dropped
  (`slot_release.ts`, decision D2 of loop rcfs-r1, 2026-12-21): nothing is
  disposed early, neither the framebuffer nor the texture. This used to
  dispose the framebuffer at once, which is unsafe. Every framebuffer that
  drew with the slot's texture holds the slot's offscreen in its `deps`
  list (cogl-journal.c:1483 `add_framebuffer_deps_cb`,
  cogl-framebuffer.c:840, mutter 18). The list is emptied only by a
  journal flush that has entries (cogl-journal.c:1389,
  cogl-framebuffer.c:873), and a clear discards the journal but keeps the
  list (cogl-framebuffer.c:533/539). Disposing the offscreen sets its
  journal to NULL (cogl-framebuffer.c:293), so that list's next flush
  crashes in `g_list_foreach` under the swap, which is crash X1 ("Fullscreen
  and maximized windows" below). The objects are now finalized when their
  last reference goes: the JS wrappers' at GC, then any `deps` list's at
  that framebuffer's next flush. `Texture2D`'s dispose was never run early
  (it is not idempotent). The framebuffer's memory, like the texture's, now
  waits for GC, so the GC-bound transient above grows by the framebuffers.
  A disabled effect (`enabled = false`) drops its slots.
- **Paint failures fall back to the normal paint** (`paint_guard.ts`).
  Planning, the texture, uniforms and every node are prepared before the
  first node is added. A throw then adds a plain `ClutterActorNode`
  instead, logs once per effect, and after 3 failures over the effect's
  life the effect paints the window normally for good. A texture
  allocation failure paints normally and is logged once, without
  disabling.
- **`LinearFilterEffect` removed** (W5): previews already go through the
  transformed mode's mipmapped copy back.
- **X11 not tested in the harness.** Xwayland would put sockets and locks
  in the shared `/tmp/.X11-unix`, next to the live session's display. By
  construction the effect reads `k` and phase from the paint target of the
  actor it is attached to (`firstChild` for X11, as before), so the painted
  child's own transform is what is planned.
- **Harness uses no dconf.** Settings go through `GSETTINGS_BACKEND=keyfile`
  under `env -i`, so no dconf-service is started or reached; the dconf mtime
  guard stays as a tripwire.

### Known limits (integration results)

- **125%, frame edge ring.** At device-pixel phase 0.5 the outermost
  device-px row or column of the frame differs (up to ~980 px per window,
  max 180 levels); everything inside it is identical (0 px). Mutter paints a
  client's partially covered edge texel through the shaped texture's
  opaque/blended region split, which an offscreen copy cannot reproduce,
  and MetaShapedTexture exposes no region API to GJS. 133% and 150% are 0 px
  at every phase. For the same reason three corner rows at 125% miss the
  0.1 px tolerance: r=12 circular measures 12.41, r=12 squircle 12.32 and
  r=30 squircle 30.24 configured-equivalent logical px. The frame edge
  itself sits on a half pixel with GTK's 14 px shadow margin.
- **Transformed paints use mipmaps only when clearly minified:** below 0.5
  device px per texel (`MIPMAP_BELOW`). Above that, bilinear's two-texel
  footprint still reads every texel, and trilinear would only soften. With
  the 2x texture at 125-150%, that means under 0.8x, 0.75x and 0.67x of
  the window's size; near-1x animation frames copy back with plain LINEAR.
  Mutter paints an unrounded clone with plain LINEAR, which aliases text
  at 0.5 (dropped strokes). The pre-declared tolerance (mean ≤ 3) was too
  strict for that; the harness uses mean ≤ 8, under 0.5% of px more than
  96 levels apart and mean luminance within 3. The 0.5 clone at 125%
  still exceeds it (0.83% over 96): the effect's copy is smoother than
  Mutter's aliased one, with no garbage (side-by-side PNG in the harness
  output).
- **Monitors at a fractional device offset.** With a 150% monitor to the
  left of a 133% one, the 133% monitor starts at device x 2133.33 (2400 px
  at 150%) or 1706.67 (1920 px). The review suspected a 1 px exact-mode
  shift from `glViewport` truncating Cogl's float viewport. There is no
  shift: no ±1 px offset of the image reduces the differences below. What
  the harness found instead, reading each stage view's own framebuffer:
  - The stage views round their viewports, so the 133% view's raster is
    off 4/3 by up to 2.5e-4 (1333 for 1333.33 px). With its 1e-4
    tolerance, the planner before the raster-scale fix made such paints
    transformed: on the 2133.33 layout the window on the 133% monitor
    differed in 16% of px (max 54 levels) from the effect off, on the
    monitor itself. Fixed
    above; those views are now 0 px inside the outermost ring with a 1:1
    buffer, and under 1% of px by at most 2 levels where Mutter resamples
    the buffer (window spanning both monitors, buffer at 1.5).
  - Screenshots of the 133% monitor (`clutter_stage_paint_to_framebuffer`
    with viewport x -2133.33 or -1706.67) still differ with the effect on
    and off: 11-13% of px, up to 63-68 levels, a softer or sharper text
    rasterization, not a shift, for a window on that monitor. Mutter's
    own screenshot of it does not match the monitor either (95-118k px).
    At 2133.33 the screenshot with the effect is identical to the
    monitor's pixels (0 px) and the one without it is not; at 1706.67
    neither is. Mutter decides how to
    sample the window from the float viewport while GL draws with the
    truncated one; not fixable from the effect.
- **Two monitors.** At one of three positions the 100% side of a window
  spanning 133% + 100% differs in 0.39% of px (max 17 levels); that side is
  a downscaled buffer, like the resampled at-rest rows. The other two
  positions are 0 px on both sides.

## Fullscreen and maximized windows

Decision (Brandon, 2026-12-21, loop rcfs-r1): no rounded-corners work on a
fullscreen or maximized window, and a state change never removes the
effect.

- **Why.** Crash X1: with rounded corners on, making a window fullscreen
  killed gnome-shell (SIGSEGV, recursive `g_list_foreach` in
  libmutter-cogl under `cogl_onscreen_swap_buffers_with_damage`, GNOME
  Shell 50.1, NVIDIA). The cause was releasing a texture slot by
  disposing its framebuffer while other framebuffers' Cogl `deps` lists
  still held it (the cache paragraph above); D2 fixed that. Fullscreen
  removed the effect (`notify::fullscreen`, the gate said no) and
  maximize did too (`notify::size`, the texture's `size-changed`); that
  removal, like disabling the effect, released the slots, so it was the
  trigger, not the cause. Suspension alone does not prevent the crash:
  with D2 reverted the headless stress below still crashes. The rule
  here is Brandon's decision on behaviour.
- **Rule.** The gate (`effect_gate.ts`) answers two questions: whether the
  window may have the effect at all (`isEligibleFor`) and whether it is
  fullscreen or maximized in either direction (`isFullscreenOrMaximized`).
  On a refresh (`effect_flow.ts`) an eligible window with the effect that
  is fullscreen or maximized is suspended: the effect and the shadow's
  `ClipShadowEffect` are disabled and the shadow made transparent
  (`suspension.ts`; opacity, because the shadow's `visible` is bound from
  the window actor). Nothing is updated while suspended: settings, focus
  and repeated notifications leave it off. When the window is neither, it
  is resumed (both effects enabled, opacity back, `visible` following the
  window) and updated with the shape settings of that moment.
- **Per window.** Only the window changing state is suspended; a settings
  change still updates every other window.
- **Start.** A window mapped fullscreen or maximized gets no effect; it is
  added when the window first becomes normal.
- **Permanent removal is unchanged.** The effect and shadow are still
  removed when the window is destroyed or the feature is disabled
  (`event_manager.ts`), and on a refresh when the window is no longer
  eligible: app excluded (also while suspended), feature off, skipped
  libadwaita/libhandy, a type that is never rounded.
- **Minimize.** The magic-lamp unminimize switches the effect and shadow
  back on when its animation ends only if the window still has them and
  is not suspended (`restoreAfterUnminimize`); resuming later restores
  them. `updateEffect` never re-enables a suspended effect.
- **State signals.** `notify::fullscreen`, `notify::maximized-horizontally`
  and `notify::maximized-vertically` refresh the window, so a state change
  without a resize is seen too; `notify::size` and `size-changed` still do.
- **Not covered by the Node tests.** The Clutter calls in
  `event_handlers.ts` (thin wrappers over `suspension.ts`) and X1 itself.
  The headless check (`just test-fullscreen`) reproduces X1's signature
  on 031ab47 (SIGSEGV in 3 of 3 runs) and not on the fix (0 of 12). It
  still does not exercise the NVIDIA EGL onscreen swap, so Brandon's
  manual test on that hardware is the proof.

## Workflow

This changes source behaviour, so it goes through the delegated-change
workflow, adapted to a local-only repo: no remotes, no PRs, no Buildkite.
That means implementing on `tester/rc-exact-scale`, a local `code-reviewer`
pass on the diff against this plan (devpc's agents daemon only has the
`default` type, so the reviewer gets the code-reviewer brief), resolving every
finding, bounded re-reviews, a final full review, and then Brandon's live
test before the merge.
