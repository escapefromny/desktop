/**
 * Tells every window where its app's tile is (its icon geometry), so the
 * shell minimizes it into the tile and restores it from there. Without one
 * the shell shrinks a window into its monitor's top left corner.
 *
 * The shell reads it before anything of ours could hear that a window is
 * being minimized, so it is kept up to date all along: `sync` runs when a
 * window gets its app, and the host calls it when the tiles, their size or
 * the dock's window change. `destroy()` takes the geometry back.
 */

import Meta from 'gi://Meta';
import Mtk from 'gi://Mtk';
import Shell from 'gi://Shell';

import type {LogOnce} from '../program/log-once.js';
import type {Rect} from './geometry.js';
import {appKey} from './model.js';
import type {Tile} from './protocol-tiles.js';
import {iconRect} from './reach.js';

export interface MinimizeDock {
    /** The dock's part of the screen at rest (`reachOf`), or null with no window. */
    reach(): Rect | null;
    tiles(): readonly Tile[];
    iconSize(): number;
}

export class DockMinimize {
    readonly #dock: MinimizeDock;
    readonly #tracker = Shell.WindowTracker.get_default();
    readonly #tracked: number;
    #destroyed = false;
    /** Aims every window at its app's tile as the dock is now; one whose app has no tile at nothing. */
    readonly sync: () => void;

    constructor(dock: MinimizeDock, log: LogOnce) {
        this.#dock = dock;
        this.sync = log.guard('failed:minimize', 'aiming windows at their tiles', () => this.#sync());
        this.#tracked = this.#tracker.connect('tracked-windows-changed', () => this.sync());
        this.sync();
    }

    destroy(): void {
        if (this.#destroyed) return;
        this.#destroyed = true;
        this.#tracker.disconnect(this.#tracked);
        for (const win of global.display.list_all_windows()) win.set_icon_geometry(null);
    }

    #sync(): void {
        if (this.#destroyed) return;
        const reach = this.#dock.reach();
        const tiles = this.#dock.tiles();
        const iconSize = this.#dock.iconSize();
        for (const win of global.display.list_all_windows()) {
            const app = this.#tracker.get_window_app(win as Meta.Window);
            const at = app ? iconRect(reach, tiles, appKey(app.get_id()), iconSize) : null;
            win.set_icon_geometry(at && new Mtk.Rectangle(at));
        }
    }
}
