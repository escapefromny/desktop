/**
 * What the program is told the dock holds: the dock's items as protocol
 * tiles, a stack's face as layers in a square of side 1000, a stack's
 * contents as a page, and the settings the program follows.
 * Pure: icons arrive as file paths, already looked up by the shell side.
 */

import {skipped} from './icon-fit.js';
import {encodeHost} from './protocol-host.js';
import type {Display, Does, Item, Page, PageKind, View} from './protocol-page.js';
import type {AppState, Config, Drag, Face, Layer, Tile} from './protocol-tiles.js';
import {
    ANIMATE_OPENING_KEY, clampIconSize, clampMagnification, clampOpacity, GRID_OPACITY_KEY,
    ICON_SIZE_KEY, MAGNIFICATION_KEY, OPACITY_KEY, SHOW_INDICATORS_KEY,
} from './settings.js';
import {GRID_OPACITY_DEFAULT} from './tuning.js';
import {glyphRect} from './stacks/apps-model.js';
import type {FolderStatus} from './stacks/folder-state.js';
import {EMPTY_LABEL, isBrokenLink, statusNote, type FileFacts} from './stacks/list-model.js';
import {pileLayers} from './stacks/pile.js';

/** The side of the square a face's layers are placed in (PROTOCOL.md "Layer"). */
export const FACE_BOX = 1000;

/** An app tile's facts, read from the shell: `fitId` is what `dock-icon-normalize-skip` names. */
export interface AppLook {
    readonly name: string;
    readonly icon: string;
    readonly state: AppState;
    readonly fitId: string;
    /** It takes dropped files (an app with a launchable app info). */
    readonly files: boolean;
    readonly drag: Drag;
}

/** An app, the Trash or Show Apps (all `app` tiles), drawn normalized unless the skip list names it. */
export function appTile(key: string, look: AppLook, skip: readonly string[]): Extract<Tile, {kind: 'app'}> {
    return {
        kind: 'app', key, name: look.name, icon: look.icon, state: look.state,
        normalize: !skipped(look.fitId, skip), files: look.files, drag: look.drag,
    };
}

/**
 * A stack tile's picture, as `stacks/tile-icon.ts`'s `TileFace` (and the
 * Applications stack's folder-with-glyph or pile), with any icon type.
 */
export type IconFace<I> =
    | {readonly kind: 'folder'; readonly dimmed: boolean; readonly icon: I; readonly glyph: I | null}
    | {readonly kind: 'pile'; readonly dimmed: boolean; readonly icons: readonly I[]};

/**
 * The protocol's face for `face`: the folder icon (with the glyph placed
 * as the tile places it), or the pile's layers back to front.
 * `path` finds an icon's file, '' for none; `fallback` stands in then.
 */
export function faceOf<I>(face: IconFace<I>, path: (icon: I) => string, fallback: {folder: string; item: string}): Face {
    if (face.kind === 'folder') {
        const glyph: Layer | null = face.glyph === null ? null : {icon: path(face.glyph), ...glyphRect(FACE_BOX), rotation: 0};
        return {kind: 'icon', icon: path(face.icon) || fallback.folder, glyph, dimmed: face.dimmed};
    }
    const layers = pileLayers(face.icons.length, FACE_BOX).map(({item, ...at}): Layer =>
        ({icon: path(face.icons[item]) || fallback.item, ...at}));
    return {kind: 'pile', layers, dimmed: face.dimmed};
}

/** The settings the program follows itself (PROTOCOL.md "Settings"). */
export function configOf(settings: {get_int(key: string): number; get_boolean(key: string): boolean}): Config {
    return {
        iconSize: clampIconSize(settings.get_int(ICON_SIZE_KEY)),
        magnification: clampMagnification(settings.get_int(MAGNIFICATION_KEY)),
        showIndicators: settings.get_boolean(SHOW_INDICATORS_KEY),
        animateOpening: settings.get_boolean(ANIMATE_OPENING_KEY),
        opacity: clampOpacity(settings.get_int(OPACITY_KEY)),
        gridOpacity: clampOpacity(settings.get_int(GRID_OPACITY_KEY), GRID_OPACITY_DEFAULT),
    };
}

/** What a file item of a page does: a broken link nothing, a folder opens inside the grid, the rest open. */
export function fileDoes(facts: FileFacts): Does {
    if (isBrokenLink(facts)) return 'nothing';
    return facts.directory ? 'folder' : 'open';
}

/** A page's own facts, as the host knows them before its items. */
export interface PageHead {
    readonly key: string;
    readonly title: string;
    readonly uri: string | null;
    readonly kind: PageKind;
}

/**
 * A stack's (or a folder's in it) page from its status and items: a folder
 * that is not there offers nothing that cannot work; a note stands in for
 * items that are not ready, or for none. `total` counts every item, `items`
 * those sent.
 */
export function pageOf(head: PageHead, status: FolderStatus, items: readonly Item[], total: number): Page {
    const ready = status === 'ready';
    return {
        key: head.key, title: head.title, uri: head.uri, kind: head.kind,
        usable: ready || status === 'loading',
        note: statusNote(status) ?? (total === 0 ? EMPTY_LABEL : null),
        total: ready ? Math.max(total, items.length) : 0,
        items: ready ? items : [],
    };
}

/**
 * `page` with as many of its items as fit in one line of a `stack`
 * message (PROTOCOL.md: a page longer than the line cap is the host's to
 * trim: fewer items, the same total). Halves until it fits, then grows
 * back by bisection, so a 1000-item page costs about ten encodes.
 */
export function fitPage(page: Page, view: View, display: Display): Page {
    const fits = (n: number) => encodeHost({type: 'stack', view, display, page: {...page, items: page.items.slice(0, n)}}).ok;
    if (fits(page.items.length)) return page;
    let good = 0;
    let bad = page.items.length;
    while (bad - good > 1) {
        const mid = Math.floor((good + bad) / 2);
        if (fits(mid)) good = mid;
        else bad = mid;
    }
    return {...page, items: page.items.slice(0, good)};
}
