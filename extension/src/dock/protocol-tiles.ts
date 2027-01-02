/**
 * The dock's own state as the host tells it: the screen, the settings the
 * program follows, and the tiles. Readers check fields in PROTOCOL.md's
 * order; writers build the canonical object (all fields, nothing else).
 */

import {
    ICON_SIZE_MAX, ICON_SIZE_MIN, MAGNIFICATION_MAX, MAGNIFICATION_MIN, MAGNIFICATION_OFF, OPACITY_MAX,
} from './tuning.js';
import {ANY, asNumber, asObj, type Obj} from './protocol-fields.js';
import {reject, type Json, type JsonObject} from './protocol.js';

/** The primary monitor in logical pixels, and its work area from the monitor's corner. */
export interface Screen {
    readonly width: number;
    readonly height: number;
    readonly scale: number;
    /** x, y, width, height. */
    readonly work: readonly [number, number, number, number];
}

/** The settings the program follows itself (PROTOCOL.md "Settings"). */
export interface Config {
    /** Resting icon size, ICON_SIZE_MIN to ICON_SIZE_MAX (`clampIconSize`). */
    readonly iconSize: number;
    /** 0 for none, else MAGNIFICATION_MIN to MAGNIFICATION_MAX (`clampMagnification`). */
    readonly magnification: number;
    readonly showIndicators: boolean;
    readonly animateOpening: boolean;
    /** Of the dock's background, in percent, 0 to OPACITY_MAX (`clampOpacity`). */
    readonly opacity: number;
    /** The same of a stack's that opens as a grid. */
    readonly gridOpacity: number;
}

export const APP_STATES = ['stopped', 'starting', 'running'] as const;
export type AppState = typeof APP_STATES[number];

/**
 * What dragging a tile does (PROTOCOL.md "Tile"): nothing; move it among
 * the pinned apps, or off the dock; pin it among them; move it among the
 * folder stacks, or off the dock; or only take it off the dock.
 */
export const DRAGS = ['none', 'pinned', 'pin', 'stack', 'remove'] as const;
export type Drag = typeof DRAGS[number];

/** One picture of a stack's tile, in a square of side 1000. */
export interface Layer {
    readonly icon: string;
    readonly x: number;
    readonly y: number;
    readonly size: number;
    /** Degrees. */
    readonly rotation: number;
}

export type Face =
    | {readonly kind: 'icon'; readonly icon: string; readonly glyph: Layer | null; readonly dimmed: boolean}
    | {readonly kind: 'pile'; readonly layers: readonly Layer[]; readonly dimmed: boolean};

export type Tile =
    /** An app, the Trash (`trash`) or Show Apps (`show-apps`). `icon` is a path, empty for none. */
    | {
        readonly kind: 'app'; readonly key: string; readonly name: string; readonly icon: string;
        readonly state: AppState; readonly normalize: boolean; readonly files: boolean; readonly drag: Drag;
    }
    | {readonly kind: 'separator'; readonly key: string}
    | {readonly kind: 'stack'; readonly key: string; readonly name: string; readonly face: Face; readonly drag: Drag};

export function readScreen(o: Obj): Screen {
    const width = o.number('width', 0, true);
    const height = o.number('height', 0, true);
    const scale = o.number('scale', 0, true);
    const work = o.list('work', (v, path) => asNumber(v, path, ANY, false));
    if (work.length !== 4) reject('bad-field', 'expected 4 numbers', o.at('work'));
    for (const i of [2, 3]) {
        if (work[i] < 0) reject('bad-field', 'expected a number at least 0', `${o.at('work')}[${i}]`);
    }
    return {width, height, scale, work: [work[0], work[1], work[2], work[3]]};
}

export function screenJson(s: Screen): JsonObject {
    return {width: s.width, height: s.height, scale: s.scale, work: [s.work[0], s.work[1], s.work[2], s.work[3]]};
}

export function readConfig(o: Obj): Config {
    const iconSize = o.uint('iconSize', ICON_SIZE_MIN, ICON_SIZE_MAX);
    const magnification = o.uint('magnification', MAGNIFICATION_OFF, MAGNIFICATION_MAX);
    if (magnification !== MAGNIFICATION_OFF && magnification < MAGNIFICATION_MIN) {
        reject('bad-field', `expected ${MAGNIFICATION_OFF} or ${MAGNIFICATION_MIN} to ${MAGNIFICATION_MAX}`,
            o.at('magnification'));
    }
    return {
        iconSize, magnification, showIndicators: o.bool('showIndicators'), animateOpening: o.bool('animateOpening'),
        opacity: o.uint('opacity', 0, OPACITY_MAX), gridOpacity: o.uint('gridOpacity', 0, OPACITY_MAX),
    };
}

export function configJson(c: Config): JsonObject {
    return {
        iconSize: c.iconSize, magnification: c.magnification, showIndicators: c.showIndicators,
        animateOpening: c.animateOpening, opacity: c.opacity, gridOpacity: c.gridOpacity,
    };
}

function readLayer(v: Json, path: string): Layer {
    const o = asObj(v, path);
    return {
        icon: o.str('icon'),
        x: o.number('x', ANY, false),
        y: o.number('y', ANY, false),
        size: o.number('size', 0, false),
        rotation: o.number('rotation', ANY, false),
    };
}

function layerJson(l: Layer): JsonObject {
    return {icon: l.icon, x: l.x, y: l.y, size: l.size, rotation: l.rotation};
}

function readFace(o: Obj): Face {
    if (o.choice('kind', ['icon', 'pile'] as const) === 'icon') {
        const icon = o.str('icon');
        const glyph = o.nullable('glyph', readLayer);
        return {kind: 'icon', icon, glyph, dimmed: o.bool('dimmed')};
    }
    return {kind: 'pile', layers: o.list('layers', readLayer), dimmed: o.bool('dimmed')};
}

function faceJson(f: Face): JsonObject {
    return f.kind === 'icon'
        ? {kind: 'icon', icon: f.icon, glyph: f.glyph === null ? null : layerJson(f.glyph), dimmed: f.dimmed}
        : {kind: 'pile', layers: f.layers.map(layerJson), dimmed: f.dimmed};
}

export function readTile(v: Json, path: string): Tile {
    const o = asObj(v, path);
    const kind = o.choice('kind', ['app', 'separator', 'stack'] as const);
    const key = o.key('key');
    switch (kind) {
    case 'app':
        return {
            kind, key, name: o.str('name'), icon: o.str('icon'), state: o.choice('state', APP_STATES),
            normalize: o.bool('normalize'), files: o.bool('files'), drag: o.choice('drag', DRAGS),
        };
    case 'separator':
        return {kind, key};
    case 'stack':
        return {kind, key, name: o.str('name'), face: readFace(o.obj('face')), drag: o.choice('drag', DRAGS)};
    }
}

export function tileJson(t: Tile): JsonObject {
    switch (t.kind) {
    case 'app':
        return {
            kind: 'app', key: t.key, name: t.name, icon: t.icon, state: t.state,
            normalize: t.normalize, files: t.files, drag: t.drag,
        };
    case 'separator':
        return {kind: 'separator', key: t.key};
    case 'stack':
        return {kind: 'stack', key: t.key, name: t.name, face: faceJson(t.face), drag: t.drag};
    }
}
