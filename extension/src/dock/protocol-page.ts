/**
 * What a stack (or a folder inside an open one) holds, and a tile's menu.
 * Readers check fields in PROTOCOL.md's order; writers build the canonical
 * object (all fields, nothing else).
 */

import {asObj, type Obj} from './protocol-fields.js';
import {reject, type Json, type JsonObject} from './protocol.js';

export const VIEWS = ['fan', 'grid', 'list'] as const;
export type View = typeof VIEWS[number];
export const DISPLAYS = ['folder', 'stack'] as const;
export type Display = typeof DISPLAYS[number];
export const PAGE_KINDS = ['folder', 'applications'] as const;
export type PageKind = typeof PAGE_KINDS[number];
export const DOES = ['open', 'folder', 'nothing'] as const;
export type Does = typeof DOES[number];

export interface Item {
    /** An app id or a file URI: what `open-item` and `enter-folder` send back. */
    readonly id: string;
    readonly label: string;
    readonly icon: string;
    readonly does: Does;
    /** Normalize the icon (not for a thumbnail). */
    readonly fit: boolean;
}

export interface Page {
    /** The stack's tile key. */
    readonly key: string;
    readonly title: string;
    /** null for the Applications stack. */
    readonly uri: string | null;
    readonly kind: PageKind;
    readonly usable: boolean;
    readonly note: string | null;
    /** How many items there are in all; at least `items.length`. */
    readonly total: number;
    readonly items: readonly Item[];
}

/** The host's own command (`menu-model`'s `MenuCommand`); the program only sends it back. */
export type MenuCommand = {readonly kind: string; readonly [key: string]: Json};

/**
 * As `menu-model` makes them. `checked` and `sensitive` may be left out when
 * encoding (false and true); decoding always fills them in.
 */
export type MenuEntry =
    | {
        readonly kind: 'item'; readonly label: string; readonly command: MenuCommand;
        readonly checked?: boolean; readonly sensitive?: boolean;
    }
    | {readonly kind: 'separator'}
    | {readonly kind: 'title'; readonly label: string}
    | {readonly kind: 'submenu'; readonly label: string; readonly items: readonly MenuEntry[]};

function readItem(v: Json, path: string): Item {
    const o = asObj(v, path);
    return {id: o.key('id'), label: o.str('label'), icon: o.str('icon'), does: o.choice('does', DOES), fit: o.bool('fit')};
}

export function readPage(o: Obj): Page {
    const page: Page = {
        key: o.key('key'),
        title: o.str('title'),
        uri: o.nullableStr('uri'),
        kind: o.choice('kind', PAGE_KINDS),
        usable: o.bool('usable'),
        note: o.nullableStr('note'),
        total: o.uint('total'),
        items: o.list('items', readItem),
    };
    if (page.total < page.items.length) reject('bad-field', 'expected at least as many as the items listed', o.at('total'));
    return page;
}

export function pageJson(p: Page): JsonObject {
    return {
        key: p.key, title: p.title, uri: p.uri, kind: p.kind, usable: p.usable, note: p.note, total: p.total,
        items: p.items.map(i => ({id: i.id, label: i.label, icon: i.icon, does: i.does, fit: i.fit})),
    };
}

export function readEntry(v: Json, path: string): MenuEntry {
    const o = asObj(v, path);
    switch (o.choice('kind', ['item', 'separator', 'title', 'submenu'] as const)) {
    case 'item':
        return {
            kind: 'item', label: o.str('label'), command: o.command('command'),
            checked: o.bool('checked'), sensitive: o.bool('sensitive'),
        };
    case 'separator':
        return {kind: 'separator'};
    case 'title':
        return {kind: 'title', label: o.str('label')};
    case 'submenu':
        return {kind: 'submenu', label: o.str('label'), items: o.list('items', readEntry)};
    }
}

export function entryJson(e: MenuEntry): JsonObject {
    switch (e.kind) {
    case 'item':
        return {kind: 'item', label: e.label, command: e.command, checked: e.checked ?? false, sensitive: e.sensitive ?? true};
    case 'separator':
        return {kind: 'separator'};
    case 'title':
        return {kind: 'title', label: e.label};
    case 'submenu':
        return {kind: 'submenu', label: e.label, items: e.items.map(entryJson)};
    }
}
