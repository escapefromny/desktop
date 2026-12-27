/**
 * Escape from New York — cabbie (Mac keys) focus source and control.
 *
 * Wires GNOME signals and the session bus to CabbieController, which holds
 * the logic. Pushes focus with SetFocus, re-applies the "Mac keys"
 * preference (the `keyboard-enabled` key) whenever the daemon gets a new bus
 * owner, and keeps the Quick Settings tile's model in step with Status().
 * What was last applied, and to which owner, outlives disable() so that a
 * lock does not undo an emergency release.
 *
 * Always enabled while the extension is: with "Mac keys" off it still has
 * to tell a restarted daemon SetEnabled(false).
 */

import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {CabbieController, type AppliedPreference} from './controller.js';
import {createBus, glibTimer, onStatusChanged, watchDaemon} from './dbus.js';
import {deriveFocus, type FocusTuple} from './focus.js';
import {tileStateOf, type TileState} from './tile.js';

const ENABLED_KEY = 'keyboard-enabled';

function readWindowFocus(): FocusTuple | null {
    const win = global.display.focus_window;
    if (!win) return null;
    const app = Shell.WindowTracker.get_default().get_window_app(win);
    return deriveFocus({
        sandboxedAppId: win.get_sandboxed_app_id(),
        gtkApplicationId: win.get_gtk_application_id(),
        trackerAppId: app ? app.get_id() : null,
        wmClass: win.get_wm_class(),
        title: win.get_title(),
    });
}

// ---------------------------------------------------------------------------
// Module state
// ---------------------------------------------------------------------------

let settings: Gio.Settings | null = null;
let controller: CabbieController | null = null;
let settingsChangedId: number | null = null;
let unwatchDaemon: (() => void) | null = null;
let unsubscribeStatus: (() => void) | null = null;
let focusWindowId: number | null = null;
let overviewIds: number[] = [];
let sessionModeId: number | null = null;
let titleWindow: Meta.Window | null = null;
let titleId: number | null = null;
// Kept across disable()/enable(): GNOME disables the extension on lock.
let applied: AppliedPreference | null = null;
const listeners = new Set<() => void>();

function notifyListeners(): void {
    for (const listener of [...listeners]) listener();
}

/** Follow `notify::title` of whichever window has focus. */
function trackFocusedTitle(): void {
    const win = global.display.focus_window;
    if (win === titleWindow) return;
    untrackTitle();
    if (win) {
        titleWindow = win;
        titleId = win.connect('notify::title', () => controller?.focusChanged());
    }
}

function untrackTitle(): void {
    if (titleWindow !== null && titleId !== null) titleWindow.disconnect(titleId);
    titleWindow = null;
    titleId = null;
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

export function enable(gSettings: Gio.Settings): void {
    settings = gSettings;
    const logLine = (message: string) => log(`[escapefromny] ${message}`);
    controller = new CabbieController(
        {
            bus: createBus(Gio.DBus.session, logLine),
            timer: glibTimer,
            readWindowFocus,
            onChanged: notifyListeners,
            savePreference: enabled => settings?.set_boolean(ENABLED_KEY, enabled),
            log: logLine,
        },
        settings.get_boolean(ENABLED_KEY),
        applied,
    );

    settingsChangedId = settings.connect(`changed::${ENABLED_KEY}`, () => {
        controller?.setEnabled(settings!.get_boolean(ENABLED_KEY));
    });

    focusWindowId = global.display.connect('notify::focus-window', () => {
        trackFocusedTitle();
        controller?.focusChanged();
    });
    trackFocusedTitle();

    overviewIds = [
        Main.overview.connect('showing', () => controller?.setOverview(true)),
        Main.overview.connect('hidden', () => controller?.setOverview(false)),
    ];
    controller.setOverview(Main.overview.visible === true);

    sessionModeId = Main.sessionMode.connect('updated', () => {
        controller?.setLocked(Main.sessionMode.isLocked === true);
    });
    controller.setLocked(Main.sessionMode.isLocked === true);

    unsubscribeStatus = onStatusChanged(Gio.DBus.session, () => controller?.statusChanged());
    unwatchDaemon = watchDaemon(
        Gio.DBus.session,
        owner => controller?.daemonAppeared(owner),
        () => controller?.daemonVanished(),
    );
}

export function disable(): void {
    // GNOME disables extensions when the session locks; push gnome-shell
    // focus on the way out so the lock screen doesn't get the last app's keys.
    // Any other disable pushes the no-source tuple (gui, empty app).
    controller?.stop(Main.sessionMode.isLocked === true);
    applied = controller?.applied ?? applied;

    unwatchDaemon?.();
    unwatchDaemon = null;
    unsubscribeStatus?.();
    unsubscribeStatus = null;
    if (sessionModeId !== null) {
        Main.sessionMode.disconnect(sessionModeId);
        sessionModeId = null;
    }
    for (const id of overviewIds) Main.overview.disconnect(id);
    overviewIds = [];
    if (focusWindowId !== null) {
        global.display.disconnect(focusWindowId);
        focusWindowId = null;
    }
    untrackTitle();
    if (settings !== null && settingsChangedId !== null) {
        settings.disconnect(settingsChangedId);
    }
    settingsChangedId = null;
    settings = null;

    notifyListeners();
    controller = null;
    listeners.clear();
}

/** What the "Mac keys" tile shows; null while cabbie is not enabled. */
export function tileState(): TileState | null {
    return controller === null ? null : tileStateOf(controller);
}

/** Call `listener` whenever `tileState()` may have changed; returns the unsubscribe. */
export function subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => listeners.delete(listener);
}

/** The tile was clicked, or the toggle keybinding pressed. */
export function activateToggle(): void {
    controller?.activateToggle();
}

export function setFeature(name: string, on: boolean): void {
    controller?.setFeature(name, on);
}

export function setSetting(name: string, value: string | boolean): void {
    controller?.setSetting(name, value);
}
