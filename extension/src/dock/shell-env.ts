/**
 * The dock's link to the shell: apps, favorites and item metadata.
 * Public shell APIs only.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import * as AppFavorites from 'resource:///org/gnome/shell/ui/appFavorites.js';

import {AppResolver} from './apps.js';
import type {AppState} from './click.js';
import type {DockEnv} from './controller.js';
import type {FavoriteChange} from './favorites.js';
import {favoritesAfter} from './favorites.js';
import type {FitSource} from './icon-fit-shell.js';
import type {DockItem} from './model.js';
import {recentToShow} from './recent.js';
import type {SettingsReader} from './settings.js';
import {RECENT_APPS_KEY, SHOW_RECENT_KEY} from './settings.js';
import {SHOW_APPS_ICON} from './tuning.js';

type Settings = DockEnv['settings'] & SettingsReader & {get_strv(key: string): string[]};

const appSystem = () => Shell.AppSystem.get_default();
const FAVORITES_KEY = 'favorite-apps';

/** Whether the favorites list can be written (it may be locked down). */
export function favoritesWritable(): boolean {
    return global.settings.is_writable(FAVORITES_KEY);
}

/**
 * Pins, unpins or moves an app by writing `org.gnome.shell favorite-apps`
 * directly, so the shell shows no "pinned to the dash" banner;
 * AppFavorites, and so the dock, follow the key. False when the key is
 * locked or nothing changes.
 */
export function changeFavorites(change: FavoriteChange): boolean {
    if (!favoritesWritable()) return false;
    const favorites = AppFavorites.getAppFavorites();
    const next = favoritesAfter(global.settings.get_strv(FAVORITES_KEY), id => favorites.isFavorite(id), change);
    return next !== null && global.settings.set_strv(FAVORITES_KEY, next);
}

export function stateOf(app: Shell.App): AppState {
    switch (app.get_state()) {
    case Shell.AppState.RUNNING: return 'running';
    case Shell.AppState.STARTING: return 'starting';
    default: return 'stopped';
    }
}

/** Connects `signals` on `source` and returns the function that disconnects them. */
function watch(source: {connect(s: string, cb: () => void): number; disconnect(id: number): void},
    signals: readonly string[], callback: () => void): () => void {
    const ids = signals.map(s => source.connect(s, () => callback()));
    return () => {
        for (const id of ids) source.disconnect(id);
    };
}

export type ShellApps = AppResolver<Shell.App>;

/** The app objects behind the dock's app ids: running ones first (window-backed apps have no other way in). */
export function makeShellApps(): ShellApps {
    return new AppResolver<Shell.App>(app => app.get_id(), id => appSystem().lookup_app(id));
}

/** A clock and one-shot timer on the main loop (a cancel after it ran does nothing). */
const mainLoopTimer = {
    now: () => GLib.get_monotonic_time() / 1000,
    later: (ms: number, callback: () => void) => {
        let id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, Math.max(1, Math.ceil(ms)), () => {
            id = 0;
            callback();
            return GLib.SOURCE_REMOVE;
        });
        return () => {
            if (id) GLib.source_remove(id);
            id = 0;
        };
    },
};

export function makeShellEnv(settings: Settings, apps: ShellApps): DockEnv {
    return {
        settings,
        timer: mainLoopTimer,
        appFacts: () => {
            const favorites = AppFavorites.getAppFavorites();
            return {
                favorites: favorites.getFavorites().map(a => a.get_id()),
                running: apps.setRunning(appSystem().get_running()),
                recent: recentToShow(settings.get_boolean(SHOW_RECENT_KEY), settings.get_strv(RECENT_APPS_KEY),
                    id => favorites.isFavorite(id), id => appSystem().lookup_app(id) !== null),
            };
        },
        watchApps: callback => {
            const offFavorites = watch(AppFavorites.getAppFavorites() as never, ['changed'], callback);
            const offApps = watch(appSystem() as never, ['app-state-changed', 'installed-changed'], callback);
            return () => {
                offFavorites();
                offApps();
            };
        },
    };
}

/** What the host needs to know about an item from the shell. */
export interface ItemLook extends FitSource {
    name: string;
}

function themedLook(name: string, fitId: string, iconName: string): ItemLook {
    return {name, fitId, gicon: Gio.ThemedIcon.new(iconName)};
}

/** `trashIcon` names the Trash's icon as the trash is now (full or empty). */
export function lookOf(item: DockItem, apps: ShellApps, trashIcon: () => string): ItemLook {
    switch (item.kind) {
    case 'show-apps':
        return themedLook('Show Apps', 'show-apps', SHOW_APPS_ICON);
    case 'trash':
        return themedLook('Trash', 'trash', trashIcon());
    case 'app': {
        const app = apps.resolve(item.appId);
        if (!app) return themedLook(item.appId, item.appId, 'application-x-executable');
        return {
            name: app.get_name() ?? item.appId,
            fitId: item.appId,
            // A window-backed app draws its window's icon, which is not this one.
            // (The cast: Shell's typings carry a second copy of Gio's.)
            gicon: app.is_window_backed() ? null : app.get_icon() as unknown as Gio.Icon,
        };
    }
    default:
        return {name: '', fitId: '', gicon: null};
    }
}
