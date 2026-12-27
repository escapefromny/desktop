/**
 * The two private shell members the host uses, each named here and
 * nowhere else:
 *
 * - `Main.overview._grab`, read: the overview's stage grab, which the host
 *   dismisses while the pointer is on the dock so its window gets input.
 * - an actor's `_delegate`, written: how the shell's drag and drop finds
 *   a drop target (`handleDragOver`, `acceptDrop`).
 *
 * Nothing here throws. Pure: the shell objects are passed in, so the Node
 * tests run them against fakes that lack the members.
 */

import type {Grab} from '../program/overview-rules.js';

export type {Grab} from '../program/overview-rules.js';

/** The overview's grab while it is shown and has one, else null (as on a shell without the field). */
export function overviewGrab(overview: unknown): Grab | null {
    try {
        const grab = (overview as {_grab?: unknown} | null | undefined)?._grab as {dismiss?: unknown} | null | undefined;
        return grab && typeof grab.dismiss === 'function' ? grab as Grab : null;
    } catch {
        return null;
    }
}

/** A DND drop target, as the shell's `dnd.js` calls it. */
export interface DropTarget {
    handleDragOver(source: unknown, actor: unknown, x: number, y: number, time: number): unknown;
    acceptDrop(source: unknown, actor: unknown, x: number, y: number, time: number): boolean;
}

/** Makes `actor` a drop target (or no longer one, with null). False when it could not be set. */
export function setDropTarget(actor: object, target: DropTarget | null): boolean {
    try {
        const delegated = actor as {_delegate?: DropTarget};
        if (target) delegated._delegate = target;
        else delete delegated._delegate;
        return true;
    } catch {
        return false;
    }
}
