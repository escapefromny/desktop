/**
 * The record of what the window buttons changed outside their own files.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * Remove undoes exactly what this records. A record that cannot be read
 * is `corrupt`, never guessed at.
 */

import type {FlatpakFacts, FlatpakRecord} from './flatpak-record.js';
import type {LayoutRecord} from './layout.js';
import {TOOLKITS, type Toolkit} from './shipped.js';

export const STATE_VERSION = 1;

export interface ToolkitRecord {
    /** We created `gtk.css`; remove deletes it once only a BOM or nothing is left. */
    createdCss: boolean;
    /** We created the `gtk-N.0` directory; remove deletes it if it is empty. */
    createdDir: boolean;
}

export interface State {
    version: typeof STATE_VERSION;
    /** One entry per toolkit we applied to. */
    toolkits: Partial<Record<Toolkit, ToolkitRecord>>;
    layout: LayoutRecord | null;
    flatpak: FlatpakRecord | null;
    /** Snap config dirs we wrote to (Snap support is not built; always empty). */
    snaps: string[];
}

export type Loaded =
    | {status: 'missing' | 'ok'; state: State}
    | {status: 'corrupt'; state: State; reason: string};

export function emptyState(): State {
    return {version: STATE_VERSION, toolkits: {}, layout: null, flatpak: null, snaps: []};
}

export function isEmptyState(state: State): boolean {
    return Object.keys(state.toolkits).length === 0 && !state.layout && !state.flatpak && state.snaps.length === 0;
}

export function serializeState(state: State): string {
    return JSON.stringify(state, null, 2) + '\n';
}

type Json = Record<string, unknown>;
const isObject = (v: unknown): v is Json => typeof v === 'object' && v !== null && !Array.isArray(v);
const isBool = (v: unknown): v is boolean => typeof v === 'boolean';
const isStr = (v: unknown): v is string => typeof v === 'string';
const isStrArray = (v: unknown): v is string[] => Array.isArray(v) && v.every(isStr);

function readToolkits(v: unknown): State['toolkits'] | string {
    if (!isObject(v)) return 'toolkits is not an object';
    const out: State['toolkits'] = {};
    for (const [name, rec] of Object.entries(v)) {
        if (!(TOOLKITS as readonly string[]).includes(name)) return `unknown toolkit ${name}`;
        if (!isObject(rec) || !isBool(rec.createdCss) || !isBool(rec.createdDir)) return `toolkit ${name} is malformed`;
        out[name as Toolkit] = {createdCss: rec.createdCss, createdDir: rec.createdDir};
    }
    return out;
}

function readLayout(v: unknown): LayoutRecord | null | string {
    if (v === null) return null;
    if (!isObject(v) || !isStr(v.saved) || !isStr(v.set)) return 'layout is malformed';
    // Records written before `pending` existed have none: they are confirmed.
    if (v.pending !== undefined && !isBool(v.pending)) return 'layout pending is malformed';
    return v.pending ? {saved: v.saved, set: v.set, pending: true} : {saved: v.saved, set: v.set};
}

function readFacts(v: unknown, what: string): FlatpakFacts | string {
    if (!isObject(v) || !isStrArray(v.added) || !isBool(v.createdFile) || !isBool(v.createdGroup) || !isBool(v.createdKey)) {
        return `${what} is malformed`;
    }
    // Records written before createdDirs existed have none: we created no dirs we know of.
    const dirs = v.createdDirs ?? [];
    if (!isStrArray(dirs) || !dirs.every(d => d.startsWith('/'))) return `${what} createdDirs is malformed`;
    // Older records may also hold `addedSeparator`, `separatorAfter` and `padding`; GLib writes
    // the list, so they mean nothing and are ignored (and not written again).
    return {
        added: v.added.slice(),
        createdFile: v.createdFile,
        createdGroup: v.createdGroup,
        createdKey: v.createdKey,
        createdDirs: dirs.slice(),
    };
}

function readFlatpak(v: unknown): FlatpakRecord | null | string {
    if (v === null) return null;
    const facts = readFacts(v, 'flatpak');
    if (isStr(facts)) return facts;
    // Without a pending part everything is confirmed (as in records written before it existed).
    const pending = (v as Json).pending;
    if (pending === undefined) return facts;
    const part = readFacts(pending, 'flatpak pending');
    if (isStr(part)) return part;
    if ((pending as Json).pending !== undefined) return 'flatpak pending is malformed';
    return {...facts, pending: part};
}

/** Reads the state file's text; `null` means there is no file. */
export function parseState(text: string | null): Loaded {
    if (text === null) return {status: 'missing', state: emptyState()};
    const corrupt = (reason: string): Loaded => ({status: 'corrupt', state: emptyState(), reason});
    let json: unknown;
    try {
        json = JSON.parse(text);
    } catch (e) {
        return corrupt(`not JSON (${(e as Error).message})`);
    }
    if (!isObject(json)) return corrupt('not an object');
    if (json.version !== STATE_VERSION) return corrupt(`unknown version ${JSON.stringify(json.version)}`);
    const toolkits = readToolkits(json.toolkits);
    if (isStr(toolkits)) return corrupt(toolkits);
    const layout = readLayout(json.layout);
    if (isStr(layout)) return corrupt(layout);
    const flatpak = readFlatpak(json.flatpak);
    if (isStr(flatpak)) return corrupt(flatpak);
    if (!isStrArray(json.snaps)) return corrupt('snaps is not a list of strings');
    return {status: 'ok', state: {version: STATE_VERSION, toolkits, layout, flatpak, snaps: json.snaps.slice()}};
}
