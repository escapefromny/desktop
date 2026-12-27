/**
 * Where each item of a stack tile's pile (Display as Stack) is drawn
 * inside the tile's icon square: the first item in the stack's order on
 * top, straight and against the tile's bottom; each one behind it a
 * little higher and tilted a few degrees (DK-48, `STACK_PILE_*` in the
 * tuning table). Every layer, tilt included, stays inside the square, so
 * the tile magnifies and is hit-tested like any other icon.
 *
 * The picture is the same on every dock edge (a pile stands upright).
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import {STACK_PILE_ITEM_SCALE, STACK_PILE_LAYER_SHIFT, STACK_PILE_ROTATIONS} from '../tuning.js';

export interface PileLayer {
    /** Which item: 0 is the first in the stack's order (drawn on top). */
    item: number;
    /** The item's square, in the tile square's pixels. */
    x: number;
    y: number;
    size: number;
    /** Tilt about the item's centre, degrees (positive clockwise, as Clutter's z rotation on screen). */
    rotation: number;
}

/**
 * The layers for `count` items in a `box` px square, back to front (draw
 * them in this order). Empty for no items or no box.
 */
export function pileLayers(count: number, box: number): PileLayer[] {
    const n = Math.max(0, Math.floor(count));
    if (n === 0 || !(box > 0)) return [];
    const size = Math.round(box * STACK_PILE_ITEM_SCALE);
    const x = Math.round((box - size) / 2);
    const out: PileLayer[] = [];
    for (let item = n - 1; item >= 0; item--) {
        out.push({
            item,
            x,
            y: Math.round(box - size - item * STACK_PILE_LAYER_SHIFT * box),
            size,
            rotation: STACK_PILE_ROTATIONS[item % STACK_PILE_ROTATIONS.length],
        });
    }
    return out;
}

/** A layer's extent once tilted: the axis-aligned box around its rotated square. */
export function tiltedBounds(layer: PileLayer): {x0: number; y0: number; x1: number; y1: number} {
    const r = Math.abs(layer.rotation) * Math.PI / 180;
    const half = layer.size * (Math.cos(r) + Math.sin(r)) / 2;
    const cx = layer.x + layer.size / 2;
    const cy = layer.y + layer.size / 2;
    return {x0: cx - half, y0: cy - half, x1: cx + half, y1: cy + half};
}
