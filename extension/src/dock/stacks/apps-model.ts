/**
 * The Applications stack as plain data (plan "Applications stack", DK-40,
 * P0.2 h): which installed apps it holds, in what order, what its tile
 * draws, and what activating one of its apps does.
 *
 * - Held: every installed app whose id can be read (`get_id()` may throw on
 *   a broken entry, as the app grid allows for), that should show in menus
 *   (`should_show()`) and that the app system knows by that id
 *   (`lookup_app`). An id seen twice is held once (the first).
 * - Order: by name only (apps have no useful dates), through the stacks'
 *   name comparison (`defaultNameCompare`: `Intl.Collator`, numeric,
 *   case- and accent-insensitive, DK-45), ties by id, so the order is total;
 *   Descending is exactly Ascending reversed (as a folder stack's Name).
 * - Tile: Display as Folder draws the themed `folder` with a small app-grid
 *   glyph on it; Display as Stack piles the first `STACK_PILE_ITEMS` apps'
 *   icons (with no apps, the folder). Never dimmed.
 * - Activating an app (from a view) launches it as a dock click on a stopped
 *   app does (DK-9: `activate()`, the overview closes, the opening bounce);
 *   an app already running is activated (its window raised) and the overview
 *   closes, as opening it from a macOS stack does.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import type {AppState, ClickAction} from '../click.js';
import {STACK_APPS_GLYPH_DROP, STACK_APPS_GLYPH_SCALE, STACK_PILE_ITEMS} from '../tuning.js';
import {type TileContent, tileContent} from './folder-state.js';
import type {SortOrder, StackDisplay} from './keys.js';
import {defaultNameCompare, type NameCompare} from './sort.js';

/** The tile's hover label. */
export const APPLICATIONS_NAME = 'Applications';
/** The tile's Folder display: the theme's plain folder, with this glyph on it (P0.2 h; no theme has `folder-applications`). */
export const APPLICATIONS_FOLDER_ICON = 'folder';
export const APPLICATIONS_GLYPH_ICON = 'view-app-grid-symbolic';

/** How the app system's entries are read (the shell passes `Gio.AppInfo` and `Shell.AppSystem` calls). */
export interface InstalledPort<I, A> {
    /** The entry's id; may throw (a broken entry). */
    id(info: I): string | null;
    /** `Gio.AppInfo.should_show()`. */
    shouldShow(info: I): boolean;
    /** The app system's app for `id` (`lookup_app`), or null. */
    lookup(id: string): A | null;
}

export interface InstalledApp<A> {
    id: string;
    app: A;
}

/** The installed apps the stack holds, in the app system's order, each id once. */
export function pickInstalled<I, A>(infos: readonly I[], port: InstalledPort<I, A>): InstalledApp<A>[] {
    const out: InstalledApp<A>[] = [];
    const seen = new Set<string>();
    for (const info of infos) {
        let id: string | null;
        try {
            id = port.id(info);
        } catch {
            continue;
        }
        if (!id || seen.has(id)) continue;
        let shown: boolean;
        try {
            shown = port.shouldShow(info);
        } catch {
            continue;
        }
        if (!shown) continue;
        const app = port.lookup(id);
        if (app === null || app === undefined) continue;
        seen.add(id);
        out.push({id, app});
    }
    return out;
}

/** What sorting an app needs: its id and the name the user sees. */
export interface AppSortFacts {
    id: string;
    displayName: string;
}

const rawCompare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

/** By name, ties by id; Descending reverses the whole comparison. */
export function appComparator(order: SortOrder, compareNames: NameCompare = defaultNameCompare):
    (a: AppSortFacts, b: AppSortFacts) => number {
    const sign = order === 'descending' ? -1 : 1;
    return (a, b) => sign * (compareNames(a.displayName, b.displayName) || rawCompare(a.id, b.id));
}

/** The apps in the stack's order. A new array; `apps` is not changed. */
export function arrangeApps<T extends AppSortFacts>(apps: readonly T[], order: SortOrder,
    compareNames: NameCompare = defaultNameCompare): T[] {
    return [...apps].sort(appComparator(order, compareNames));
}

/** What the tile draws: the folder (with the glyph) or the pile of the first apps. */
export function applicationsTileContent<T>(display: StackDisplay, apps: readonly T[], pile = STACK_PILE_ITEMS): TileContent<T> {
    return tileContent(display, {status: 'ready', items: apps}, pile);
}

/** The glyph's square inside a `box` px tile: centred across, a little below the middle (on the folder's front). */
export function glyphRect(box: number): {x: number; y: number; size: number} {
    if (!(box > 0)) return {x: 0, y: 0, size: 0};
    const size = Math.max(1, Math.round(box * STACK_APPS_GLYPH_SCALE));
    const x = Math.round((box - size) / 2);
    const y = Math.min(box - size, Math.round((box - size) / 2 + box * STACK_APPS_GLYPH_DROP));
    return {x, y, size};
}

/** What activating an app in the stack does, given its state now (see the module comment). */
export function stackAppAction(state: AppState): ClickAction {
    return state === 'stopped' ? {kind: 'launch'} : {kind: 'activate'};
}

/** What a dock refresh does to the Applications stack, given whether it is made now and its switch. */
export function applicationsStep(made: boolean, show: boolean): 'make' | 'keep' | 'drop' | 'none' {
    if (show) return made ? 'keep' : 'make';
    return made ? 'drop' : 'none';
}

/** What a change to the stack's keys needs: a re-sort (Order), and whether anything shown changed at all. */
export function applicationsChange(old: StackChoicesLike, next: StackChoicesLike): {resort: boolean; changed: boolean} {
    const resort = old.order !== next.order;
    return {resort, changed: resort || old.display !== next.display || old.view !== next.view};
}

interface StackChoicesLike {
    order: SortOrder;
    display: StackDisplay;
    view: string;
}
