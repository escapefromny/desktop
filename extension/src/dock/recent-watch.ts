/**
 * Keeps `dock-recent-apps` (`recent.ts` decides): on each launch of an app
 * that is not pinned (stopped -> starting or running, from the dock or
 * anywhere else) the app goes to the front of the list; on a favorites
 * change, pinned apps leave it. The list is kept whether or not the dock
 * shows it (`dock-show-recent`), so turning the section on shows the real
 * recent apps. The controller follows the key and shows the list.
 *
 *   Shell.AppSystem   app-state-changed
 *   AppFavorites      changed
 */

import type Gio from 'gi://Gio';
import Shell from 'gi://Shell';
import * as AppFavorites from 'resource:///org/gnome/shell/ui/appFavorites.js';

import {afterLaunch, cleanRecent, LaunchWatch, sameList} from './recent.js';
import {RECENT_APPS_KEY} from './settings.js';
import {stateOf} from './shell-env.js';

type Source = {connect(signal: string, callback: (...args: never[]) => unknown): number; disconnect(id: number): void};

export class DockRecent {
    readonly #settings: Gio.Settings;
    readonly #log: (message: string) => void;
    readonly #launches = new LaunchWatch();
    readonly #signals: [Source, number][] = [];

    constructor(settings: Gio.Settings, log: (message: string) => void) {
        this.#settings = settings;
        this.#log = log;
        const appSystem = Shell.AppSystem.get_default();
        this.#launches.seed(appSystem.get_running().map(app => ({id: app.get_id(), state: stateOf(app)})));
        try {
            this.#on(appSystem, 'app-state-changed', (_s: unknown, app: Shell.App) => this.#stateChanged(app));
            this.#on(AppFavorites.getAppFavorites(), 'changed', () => this.#write(list => list));
        } catch (e) {
            this.destroy();
            throw e;
        }
    }

    destroy(): void {
        for (const [source, id] of this.#signals) source.disconnect(id);
        this.#signals.length = 0;
    }

    #on(source: unknown, signal: string, callback: (...args: never[]) => void): void {
        const s = source as Source;
        this.#signals.push([s, s.connect(signal, callback)]);
    }

    #stateChanged(app: Shell.App): void {
        try {
            const id = app.get_id();
            if (!this.#launches.note(id, stateOf(app))) return;
            this.#write(list => afterLaunch(list, id, ...this.#facts()));
        } catch (e) {
            this.#log(`[escapefromny] dock: tracking recent apps failed: ${e}`);
        }
    }

    #facts(): [(id: string) => boolean, (id: string) => boolean] {
        const favorites = AppFavorites.getAppFavorites();
        const appSystem = Shell.AppSystem.get_default();
        return [id => favorites.isFavorite(id), id => appSystem.lookup_app(id) !== null];
    }

    /** Writes `change(list)`, cleaned, when it differs from the key and the key can be written. */
    #write(change: (list: readonly string[]) => readonly string[]): void {
        try {
            const list = this.#settings.get_strv(RECENT_APPS_KEY);
            const next = cleanRecent(change(list), ...this.#facts());
            if (sameList(list, next) || !this.#settings.is_writable(RECENT_APPS_KEY)) return;
            this.#settings.set_strv(RECENT_APPS_KEY, next);
        } catch (e) {
            this.#log(`[escapefromny] dock: writing ${RECENT_APPS_KEY} failed: ${e}`);
        }
    }
}
