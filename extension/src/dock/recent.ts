/**
 * Recent apps (plan D7, DK-9): the last `RECENT_MAX` apps launched that
 * are not pinned, newest first, kept in `dock-recent-apps` across logins.
 *
 * - A launch is an app going from stopped to starting or running (the app
 *   system's `app-state-changed`), wherever it was launched from.
 *   `LaunchWatch` remembers each app's last state to tell a launch from
 *   starting -> running.
 * - Only apps with a stable desktop-file id count: window-backed apps
 *   (`window:N`) are skipped, as are favorites.
 * - Pinning an app takes it off the list; ids of apps no longer installed
 *   are not shown and are dropped from the key on its next write.
 * - The dock shows the list (when `dock-show-recent` is on) after the
 *   running apps; `buildItems` leaves out the ones already shown as pinned
 *   or running.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import type {AppState} from './click.js';
import {RECENT_MAX} from './tuning.js';

type Has = (appId: string) => boolean;

/** Whether an id can be in the list: a desktop-file id, not a window-backed `window:N`. */
export function trackable(appId: string): boolean {
    return appId.endsWith('.desktop') && !appId.startsWith('window:') && !appId.includes('/');
}

/** The list cleaned: no duplicates, nothing pinned, nothing uninstalled, nothing untrackable, at most `RECENT_MAX`. */
export function cleanRecent(list: readonly string[], pinned: Has, installed: Has): string[] {
    const out: string[] = [];
    for (const id of list) {
        if (out.length >= RECENT_MAX) break;
        if (out.includes(id) || !trackable(id) || pinned(id) || !installed(id)) continue;
        out.push(id);
    }
    return out;
}

/**
 * The list after `appId` was launched: it moves to the front (or comes
 * in there, pushing the oldest out). A pinned or untrackable app leaves
 * the list as it is, cleaned.
 */
export function afterLaunch(list: readonly string[], appId: string, pinned: Has, installed: Has): string[] {
    const front = trackable(appId) && !pinned(appId) ? [appId] : [];
    return cleanRecent([...front, ...list.filter(id => id !== appId)], pinned, installed);
}

/** What the dock shows: the cleaned list when `dock-show-recent` is on, else nothing. */
export function recentToShow(show: boolean, list: readonly string[], pinned: Has, installed: Has): string[] {
    return show ? cleanRecent(list, pinned, installed) : [];
}

export function sameList(a: readonly string[], b: readonly string[]): boolean {
    return a.length === b.length && a.every((id, i) => id === b[i]);
}

/** A launch is a stopped app (or one never seen) that is now starting or running. */
export function isLaunch(previous: AppState | undefined, next: AppState): boolean {
    return (previous ?? 'stopped') === 'stopped' && next !== 'stopped';
}

/** Each app's last state, to tell a launch from starting -> running. */
export class LaunchWatch {
    readonly #states = new Map<string, AppState>();

    /** Apps already running when the dock starts: not launches. */
    seed(apps: readonly {id: string; state: AppState}[]): void {
        for (const {id, state} of apps) this.note(id, state);
    }

    /** Records `state` for `appId`; true when it is a launch. */
    note(appId: string, state: AppState): boolean {
        const launch = isLaunch(this.#states.get(appId), state);
        if (state === 'stopped') this.#states.delete(appId);
        else this.#states.set(appId, state);
        return launch;
    }

    /** Apps the watch holds (running or starting). */
    get size(): number {
        return this.#states.size;
    }
}
