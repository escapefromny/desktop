# Plan: let the user exclude apps from rounded corners, with no flash

Status: approved (Brandon, 2026-12-17)
Owner: Brandon Sneed
Base: `tester/rc-exact-scale` @ e020ece (merges to main first; rebase onto
main after it lands)
Branch: `tester/rc-app-skip`, worktree `~/work/build/rc-app-skip-wt`
Date: 2026-12-17

## Objective

The user can exclude specific apps from EscapeFromNY's window borders. An
excluded app's windows get no `ExactScaleRoundedEffect`, no offscreen copy
and no shadow actor, and never show them for even one frame, including the
first window after login. Excluding or un-excluding an app takes effect on
its open windows immediately.

The first user is Stereotype (gpui, Wayland app id `stereotype`). It draws
its own window shape, and our rounding and shadow on top of it ruin the
look.

## Why not border configs

Border configs (`configs/borders/`, resolved by snake) are the wrong home:

- They can only change values. `border-radius: 0` still attaches
  `ExactScaleRoundedEffect` and the shadow actor. Since rc-exact-scale that
  no longer blurs (the effect is pixel-exact at normal size), but the
  shadow still sits around a window that draws its own shape, and every
  paint still goes through the effect's offscreen copy. Excluding skips the
  copy entirely.
- They arrive late. `extension.ts#onFocusChangedForBorders` asks snake
  `GetBorderConfig` over D-Bus when focus changes, after `onAddEffect` has
  already added the effect at map time. An "off" setting there would remove
  the effect after it appeared: a visible flash.
- An exclusion is the user's choice, not shipped per-app data.

Value overrides arriving on focus change are the existing behaviour and stay
as they are; only "no effect at all" needs to be known before map.

## Design

### GSettings key

In `extension/schemas/org.gnome.shell.extensions.escapefromny.gschema.xml`,
beside `skip-libadwaita` and `skip-libhandy`:

```xml
<key name="excluded-apps" type="as">
  <summary>Apps that never get rounded corners, borders or shadows</summary>
  <description>App ids: the window's GTK application id, or its WM_CLASS when it has none.</description>
  <default>[]</default>
</key>
```

The extension reads GSettings synchronously in the Shell process, so the
check needs no D-Bus and doesn't depend on snake running.

### App id helper

One function, used everywhere the extension needs a window's app id for
borders:

```ts
export function windowAppId(win: Meta.Window): string {
    return win.gtk_application_id ?? win.wm_class ?? '';
}
```

Today two definitions disagree: `extension.ts` uses
`gtk_application_id ?? wm_class`; `onAddEffect` and `refreshRoundedCorners`
use `gtk_application_id ?? get_wm_class_instance()`. They match on Wayland
(Mutter uses the app id for both) but not for an X11 app whose class and
instance differ, which then silently misses its border override. All three
call sites switch to `windowAppId`, which also fixes that.

### The check

`roundedCorners/manager/utils.ts#shouldEnableEffect`: after the
`wm_class_instance` null check and the window-type check, and before
`getAppType` (which reads `/proc/<pid>/maps`), return false when
`windowAppId(win)` is in `excluded-apps`.

The list is read from `prefs` directly, not through `getPref`: border
configs must not be able to override a user's exclusion. Add
`'excluded-apps': string[]` to `Schema` for typing, but keep it out of the
override path (a small `isExcluded(appId)` in `utils/settings.ts`).

Matching is exact and case-sensitive, like app ids in border configs.

### Live changes

No new code. `event_manager.ts` already connects `prefs` `changed` to
`onSettingsChanged` → `refreshAllRoundedCorners()`, and
`refreshRoundedCorners` already removes the effect when `shouldEnableEffect`
turns false and adds it when it turns true.

### Prefs UI

`extension/src/prefs-rounded-corners.ts`, below the libadwaita/libhandy
switches: an "Excluded apps" group listing the ids with a remove button
each, and an add row taking an app id. Until it ships,
`gsettings set org.gnome.shell.extensions.escapefromny excluded-apps "['stereotype']"`
works (with the extension's schema dir if it isn't installed system-wide).

**Pick from running windows** (in scope). The add row's primary action is
a list of the apps that have windows open right now, each with its icon and
name and its app id as the subtitle; typing an id stays as the fallback for
apps that aren't running.

Prefs run in their own process and can't see Shell windows, so the extension
answers for them: a small D-Bus object the extension exports on the session
bus while rounded corners are enabled (e.g. `ListWindowApps() → a(sss)`:
app id, display name, icon name), built from `global.get_window_actors()`
with the same `windowAppId` and the window-type filter `shouldEnableEffect`
uses, deduplicated by app id. Name and icon come from
`Shell.WindowTracker.get_window_app`, falling back to the app id and a
generic icon. If the call fails (extension disabled, Shell restarting), the
list is hidden and the typed-id row remains.

Decided (Brandon, 2026-12-17): it lives in the extension. snake only
learns about windows from the extension's focus calls, so it would have to
be fed the window list to answer, adding a hop and a stale copy for no
gain.

## Work items

- **W1** schema key `excluded-apps`.
- **W2** `windowAppId` helper; switch `extension.ts`, `onAddEffect` and
  `refreshRoundedCorners` to it.
- **W3** `isExcluded` in `utils/settings.ts`; check in `shouldEnableEffect`.
- **W4** prefs UI group: list, remove, typed-id add row.
- **W4b** `ListWindowApps` D-Bus object in the extension; running-window
  picker in the prefs group.
- **W5** confirm Stereotype's ids on devpc (expect `gtk_application_id`
  null, `wm_class` `stereotype`), then exclude it and check by eye.
- **W6** prefs: rename the "Border Radius" row under Corners to "Corner
  Radius" (and its local variables). The GSettings key stays
  `border-radius`: renaming it would drop users' saved values and break
  border configs that set it.
- **W7** border style: `border-style` key, System colors from the theme,
  prefs selector (see below).

### Border style: System or Custom

**Why.** Width 0 costs nothing in the shader (it only does border work when
`abs(borderWidth) > 0.9`; `borderWidth` is a uniform, so no divergence), but
it looks wrong. Apps that draw their own 1px edge line (RustDesk/Flutter,
Stereotype/gpui; devpc screenshot 2026-12-17) keep that line on the straight
edges and lose it where our corner clip cuts across, leaving stubs and
specks at the corners. An inner border of at least 1 logical px paints over
that outer ring all the way round, curve included, and hides it for any app
with no per-app config. So there is no "off": there is a border you picked
and one that matches the system.

**Setting.** New key `border-style`, enum `'system' | 'custom'`.

- **System**: inner border, 1 logical px (so `1 × scale` device px, which
  covers an app's 1px line exactly at fractional scales), in the theme's
  window outline color: one for focused windows, one for unfocused, for the
  current light/dark scheme. `border-width`, `active-border-color` and
  `inactive-border-color` are ignored, not changed, so switching back to
  Custom restores them.
- **Custom**: today's behaviour, unchanged: `border-width` (−20…20, 0
  allowed) and the two colors.

**Theme colors.** System uses GNOME's appearance values as they are: the
outline libadwaita draws around its own windows, for the current
`org.gnome.desktop.interface color-scheme` (dark or light), focused and
unfocused. Read the exact values from the libadwaita stylesheet for the
GNOME version on devpc rather than guessing them, and keep them in one
table in the extension. Refresh all windows when the scheme changes. No
tuning of our own: anyone who wants a different look uses Custom (Brandon,
2026-12-17). Whether GNOME's outline fully hides a given app's edge line is
checked on devpc, not designed around.

**Code.**
- `utils/settings.ts`: a `borderAppearance(win)` helper returns
  `{width, color}` from `border-style`, focus and scheme.
  `refreshRoundedCorners` in `event_handlers.ts` passes it to
  `ExactScaleRoundedEffect.updateUniforms` (the `borderWidth` and
  `borderColor` it builds today from `getPref('border-width')` and
  `getBorderColor`) instead of reading the keys directly. The shader's
  border logic (`abs(borderWidth) > 0.9`) is unchanged on rc-exact-scale.
- Border configs: an override of `border-width` or the colors applies under
  Custom only. Under System it is ignored: System is the system look
  everywhere, and a per-app look is what Custom plus a border config is for
  (Brandon, 2026-12-17). Padding overrides still apply under both.
- Prefs (`prefs-rounded-corners.ts`, Borders group): a System / Custom
  selector at the top; width and the two color rows are insensitive under
  System.

**Default: `system`** (Brandon, 2026-12-17). This changes the look for
anyone still on today's default 4px blue/grey border; their saved values
(if any) come back when they pick Custom.

### Follow-up spike (not this branch): invisible edge

For the outermost device pixel ring, the shader samples the window texture
a pixel or two further in along the edge's normal and uses that color, so
the edge matches the app's own content: no visible line, and the app's edge
line is gone everywhere. One extra texture read, only in the edge band.
Prototype it on top of the exact-scale effect, compare against System on
RustDesk, Stereotype (not excluded) and a libadwaita app, then decide
whether it becomes a third style.

## Tests

Extension node unit tests in `extension/tests/`:

- `windowAppId`: GTK window → GTK id; Wayland window with no GTK id →
  `wm_class`; X11 window with class ≠ instance → `wm_class`; nothing set →
  `''`.
- `isExcluded`: empty list; exact match; case differs → not excluded;
  `''` never excluded.
- `shouldEnableEffect` returns false for an excluded app and never calls
  `getAppType`; returns as before for a non-excluded app.
- a border override can't un-exclude: with `withOverrides` active for the
  app, an excluded app stays excluded.
- `onAddEffect` for an excluded window adds neither the effect nor the
  shadow.
- refresh: adding an open app's id removes its effect and shadow; removing
  it adds them back.
- border overrides still reach non-excluded windows under the new key
  helper (regression for the call sites switched in W2).
- `ListWindowApps`: windows deduplicated by app id; non-normal windows
  (popups, tooltips) excluded; app without a `Shell.App` falls back to its
  id and a generic icon; already-excluded apps still listed (the UI marks
  them).
- prefs picker: call failure hides the list and leaves the typed-id row;
  choosing an app appends its id once (no duplicates).
- `borderAppearance`: System returns width 1 and the focused/unfocused
  color for each scheme regardless of `border-width` and the color keys;
  Custom returns the keys (and border-config overrides) unchanged; width 0
  under Custom stays 0.
- scheme change refreshes uniforms on all windows; focus change swaps the
  System color.
- switching System → Custom restores the user's width and colors
  untouched.

Fractional harness (`extension/tests/fractional/`, headless GNOME Shell,
not the live session; add cases beside the existing ones in `cases*.py`):
- an excluded test window has no effect and no shadow actor from its first
  painted frame, and its pixels match the no-effect reference;
- excluding and un-excluding an open window removes and restores the
  effect and shadow;
- `border-style` System at 133% (and the harness's other scales): a 1
  logical px inner border in the scheme's outline color along the whole
  contour, corners included, for light and dark, focused and unfocused;
  Custom matches today's `case_border` results;
- `excluded-apps` also keeps the overview shadow off
  (`patch/add_shadow_in_overview.ts` gates on `shouldEnableEffect`).

Only at the end, by eye on devpc: Stereotype excluded, cold and warm launch;
RustDesk under System, light and dark.

## Interaction with other work

Built on `rc-exact-scale`, which replaced `Shell.GLSLEffect`,
`rounded_corners_effect.ts` and `LinearFilterEffect` with
`ExactScaleRoundedEffect` (`effect/exact_scale_rounded_effect.ts`, with
`paint_plan.ts`, `texture_cache.ts`, `paint_guard.ts`, `shape_uniforms.ts`)
and made `windowScaleFactor()` read the layout from the stage views. The
exclusion hook is still `shouldEnableEffect` in `manager/utils.ts`; border
style hooks in `refreshRoundedCorners`. If rc-exact-scale changes during its
final review, rebase onto its new head before review here.

## Out of scope

- RustDesk's `rustdesk.json` (padding 4 on every side) is applied on devpc
  (journal, 15:28:14) yet RustDesk still shows its edge line and corner
  stubs: padding isn't insetting the clip the way the config intends.
  Ignored for now (Brandon, 2026-12-17).
- The invisible-edge spike above.

## Brandon's additions

- Running-window picker for exclusions: in scope.
- Rename Border Radius → Corner Radius.
- Border style System (theme-colored 1px line) instead of "borders off".
