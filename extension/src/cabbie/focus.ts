/**
 * Focus tuples pushed to cabbie through `SetFocus`.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

/** (app_id, wm_class, title), as `SetFocus(s, s, s)` takes it. */
export type FocusTuple = readonly [appId: string, wmClass: string, title: string];

/**
 * Pushed while the overview is shown, while the session is locked, and
 * when no window has focus: in all three cases gnome-shell itself owns the
 * keyboard.
 */
export const SHELL_FOCUS: FocusTuple = ['org.gnome.Shell', 'gnome-shell', ''];

/**
 * Pushed when the extension is disabled other than for a lock: there is no
 * focus source any more, and keys.md says cabbie then treats focus as `gui`
 * with an empty app. This is also the daemon's focus before any `SetFocus`.
 */
export const NO_SOURCE_FOCUS: FocusTuple = ['', '', ''];

/** What the shell knows about a window, read through Meta.Window. */
export interface WindowFacts {
    /** `get_sandboxed_app_id()`: Flatpak or Snap app id. */
    sandboxedAppId: string | null;
    /** `get_gtk_application_id()`: the GtkApplication id. */
    gtkApplicationId: string | null;
    /** `Shell.WindowTracker.get_window_app(win).get_id()`. */
    trackerAppId: string | null;
    /** `get_wm_class()`. */
    wmClass: string | null;
    /** `get_title()`. */
    title: string | null;
}

/**
 * The app id cabbie sees, first non-empty of:
 *
 * 1. the sandboxed app id (Flatpak/Snap), which is authoritative when set;
 * 2. the GTK application id;
 * 3. the window tracker's app, minus the `.desktop` suffix. The tracker
 *    matches windows to desktop files (startup notification, WM class,
 *    `StartupWMClass`), so this is how X11 and non-GTK apps get a desktop
 *    id. Its synthetic `window:<n>` ids for unmatched windows are skipped;
 * 4. the WM class.
 */
export function deriveAppId(win: WindowFacts): string {
    if (win.sandboxedAppId) return win.sandboxedAppId;
    if (win.gtkApplicationId) return win.gtkApplicationId;
    const tracked = win.trackerAppId ?? '';
    if (tracked !== '' && !tracked.startsWith('window:')) {
        const id = tracked.endsWith('.desktop')
            ? tracked.slice(0, -'.desktop'.length)
            : tracked;
        if (id !== '') return id;
    }
    return win.wmClass ?? '';
}

/** The focus tuple for a window. */
export function deriveFocus(win: WindowFacts): FocusTuple {
    return [deriveAppId(win), win.wmClass ?? '', win.title ?? ''];
}

/** What to push: gnome-shell while it owns the keyboard, else the window. */
export function effectiveFocus(
    shellOwnsKeyboard: boolean,
    window: FocusTuple | null,
): FocusTuple {
    if (shellOwnsKeyboard || window === null) return SHELL_FOCUS;
    return window;
}

export function sameFocus(a: FocusTuple | null, b: FocusTuple | null): boolean {
    if (a === null || b === null) return a === b;
    return a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
}
