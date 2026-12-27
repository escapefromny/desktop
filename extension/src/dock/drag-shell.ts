/**
 * Apps dragged onto the program's dock in the overview are pinned where a
 * gap opens for them (`drag-model.ts`), as GNOME's dash does. The shell's
 * drags pick their target among all actors with `PickMode.ALL`, whatever
 * they take clicks for, so the layer with the program's windows is hidden
 * from that pick while one runs (else it swallows every drop it covers);
 * the target is the host's own strip along the dock's edge, made one
 * through its `_delegate` (`private-api.ts`). A drag monitor closes the gap
 * when the drag leaves the strip.
 *
 * Every drag ends in `#end` (dropped, cancelled, the overview hidden, or
 * `destroy()`): the layer pickable again, the gap closed, the delegate and
 * the monitor removed.
 */

import type Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import * as AppFavorites from 'resource:///org/gnome/shell/ui/appFavorites.js';
import * as DND from 'resource:///org/gnome/shell/ui/dnd.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from '../program/log-once.js';
import {draggedApp, dropPlan} from './drag-model.js';
import type {Rect} from './geometry.js';
import {setDropTarget} from './private-api.js';
import type {Tile} from './protocol-tiles.js';
import {changeFavorites, favoritesWritable} from './shell-env.js';

export interface DragDock {
    /** The layer the program's windows are lifted into. */
    readonly layer: Clutter.Actor;
    /** The shell's own strip along the dock's edge: the drop target. */
    readonly strip: Clutter.Actor;
    reach(): Rect | null;
    tiles(): readonly Tile[];
    iconSize(): number;
    /** Opens a gap before that tile, or closes it (null). */
    gap(place: number | null): void;
}

interface Monitor {
    dragMotion(event: {targetActor: Clutter.Actor | null}): number;
}

export class DockDrag {
    readonly #dock: DragDock;
    readonly #log: LogOnce;
    readonly #ids: number[] = [];
    readonly #monitor: Monitor;
    #dragging = false;
    #open: number | null = null;

    constructor(dock: DragDock, log: LogOnce) {
        this.#dock = dock;
        this.#log = log;
        this.#monitor = {
            dragMotion: log.guard('drag:motion', 'following the drag', (e: {targetActor: Clutter.Actor | null}) =>
                this.#motion(e.targetActor), DND.DragMotionResult.CONTINUE),
        };
        const on = (signals: string[], run: () => void) => {
            for (const s of signals) this.#ids.push(Main.overview.connect(s, log.guard(`drag:${s}`, `following ${s}`, run)));
        };
        on(['item-drag-begin', 'window-drag-begin'], () => this.#begin());
        on(['item-drag-end', 'item-drag-cancelled', 'window-drag-end', 'window-drag-cancelled', 'hidden'], () => this.#end());
    }

    /** A new program starts with no gap: the next one opens afresh. */
    forget(): void {
        this.#open = null;
    }

    destroy(): void {
        this.#end();
        for (const id of this.#ids) Main.overview.disconnect(id);
        this.#ids.length = 0;
    }

    #gap(place: number | null): void {
        if (place === this.#open) return;
        this.#open = place;
        this.#dock.gap(place);
    }

    #begin(): void {
        Shell.util_set_hidden_from_pick(this.#dock.layer, true);
        if (this.#dragging) return;
        this.#dragging = true;
        // Called by the shell's dnd.js: a throw would go into its drag code.
        setDropTarget(this.#dock.strip, {
            handleDragOver: this.#log.guard('drag:over', 'following a drag over the dock', (source: unknown) => {
                const plan = this.#plan(source);
                this.#gap(plan?.change ? plan.gap : null);
                return plan?.change ? DND.DragMotionResult.MOVE_DROP : DND.DragMotionResult.NO_DROP;
            }, DND.DragMotionResult.NO_DROP),
            acceptDrop: this.#log.guard('drag:drop', 'taking a drop', (source: unknown) => {
                const plan = this.#plan(source);
                this.#gap(null);
                return plan?.change ? changeFavorites(plan.change) : false;
            }, false),
        });
        DND.addDragMonitor(this.#monitor);
    }

    #end(): void {
        Shell.util_set_hidden_from_pick(this.#dock.layer, false);
        this.#gap(null);
        if (!this.#dragging) return;
        this.#dragging = false;
        setDropTarget(this.#dock.strip, null);
        DND.removeDragMonitor(this.#monitor);
    }

    #plan(source: unknown) {
        const [x] = global.get_pointer();
        return dropPlan({
            app: draggedApp(source),
            writable: favoritesWritable(),
            pointerX: x,
            reach: this.#dock.reach(),
            tiles: this.#dock.tiles(),
            pinned: AppFavorites.getAppFavorites().getFavorites().map(a => a.get_id()),
            iconSize: this.#dock.iconSize(),
        });
    }

    #motion(target: Clutter.Actor | null): number {
        if (target !== this.#dock.strip) this.#gap(null);
        return DND.DragMotionResult.CONTINUE;
    }
}
