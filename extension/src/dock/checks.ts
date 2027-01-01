/**
 * What the host last sent the current program, and whether a message from
 * it still makes sense against that (PROTOCOL.md "Program to host"): a key
 * that is a tile now, an item the host sent in that stack's last page (or
 * the last folder it opened inside it), a command that was in the last
 * menu for that key. Anything else is ignored, so a stale or forged
 * message never reaches the shell. Forgotten when the program goes: a new
 * one starts from nothing. Pure.
 */

import {mayArrange, mayRemove} from './arrange.js';
import type {HostMessage} from './protocol-host.js';
import type {Item, MenuEntry, Page} from './protocol-page.js';
import type {ProgramMessage} from './protocol-program.js';
import {shownTo} from './protocol-text.js';
import {LOG_EXCERPT_BYTES, type Json} from './protocol.js';
import type {Tile} from './protocol-tiles.js';

/** At most this many files in one drop (a drop names paths the user picked; more is not a drop). */
export const MAX_DROPPED_FILES = 4096;

/** `v` as JSON with every object's keys sorted: equal values give equal strings. */
export function canonical(v: Json | undefined): string {
    if (v === null || typeof v !== 'object') return JSON.stringify(v ?? null);
    if (Array.isArray(v)) return `[${v.map(canonical).join(',')}]`;
    const o = v as {readonly [key: string]: Json};
    return `{${Object.keys(o).sort().map(k => `${JSON.stringify(k)}:${canonical(o[k])}`).join(',')}}`;
}

/** Every command in `entries`, submenus included, as canonical JSON. */
export function commandsIn(entries: readonly MenuEntry[]): string[] {
    const out: string[] = [];
    for (const e of entries) {
        if (e.kind === 'item') out.push(canonical(e.command));
        else if (e.kind === 'submenu') out.push(...commandsIn(e.items));
    }
    return out;
}

/** A key, id or uri from the program, for the log line that says why its message was ignored. */
const shown = (text: string) => shownTo(text, LOG_EXCERPT_BYTES);

export class Sent {
    #tiles = new Map<string, Tile>();
    #menus = new Map<string, readonly string[]>();
    #pages = new Map<string, Page>();
    #folders = new Map<string, Page>();

    /** Forgets everything (the program is gone). */
    reset(): void {
        this.#tiles.clear();
        this.#menus.clear();
        this.#pages.clear();
        this.#folders.clear();
    }

    /** The host sent `m` to the current program. */
    sent(m: HostMessage): void {
        switch (m.type) {
        case 'tiles':
            this.#tiles = new Map(m.tiles.map(t => [t.key, t]));
            for (const map of [this.#menus, this.#pages, this.#folders] as Map<string, unknown>[]) {
                for (const key of [...map.keys()]) if (!this.#tiles.has(key)) map.delete(key);
            }
            break;
        case 'menu':
            this.#menus.set(m.key, commandsIn(m.entries));
            break;
        case 'stack':
            this.#pages.set(m.page.key, m.page);
            break;
        case 'subfolder':
            this.#folders.set(m.page.key, m.page);
            break;
        default:
            break;
        }
    }

    tile(key: string): Tile | null {
        return this.#tiles.get(key) ?? null;
    }

    /** Null when `m` may be carried out, else why it is ignored (logged: what it names from `m` is cut). */
    check(m: ProgramMessage): string | null {
        switch (m.type) {
        case 'hello':
        case 'pong':
        case 'shape':
        case 'show-apps':
            return null;
        case 'click':
        case 'ask-menu':
            return this.#tiles.has(m.key) ? null : `${shown(m.key)} is not a tile`;
        case 'drop-files': {
            const tile = this.#tiles.get(m.key);
            if (!tile || tile.kind !== 'app' || !tile.files) return `${shown(m.key)} takes no files`;
            if (m.files.length === 0 || m.files.length > MAX_DROPPED_FILES) return `${m.files.length} files`;
            return m.files.every(f => f.startsWith('/')) ? null : 'a path that is not absolute';
        }
        case 'command': {
            if (!this.#tiles.has(m.key)) return `${shown(m.key)} is not a tile`;
            return this.#menus.get(m.key)?.includes(canonical(m.command)) ? null : `not in the last menu for ${shown(m.key)}`;
        }
        case 'open-item':
            return this.#item(m.key, m.id, 'open') ? null : `${shown(m.id)} is not an item to open in ${shown(m.key)}`;
        case 'enter-folder':
            return this.#item(m.key, m.uri, 'folder') ? null : `${shown(m.uri)} is not a folder in ${shown(m.key)}`;
        case 'arrange':
            return mayArrange(this.#tiles, m.key, m.before) ? null
                : `${shown(m.key)} does not go before ${m.before === null ? 'nothing' : shown(m.before)}`;
        case 'remove':
            return mayRemove(this.#tiles, m.key) ? null : `${shown(m.key)} does not come off the dock`;
        case 'show-folder':
            return this.#folderShown(m.uri) ? null : `${shown(m.uri)} is not a folder the host sent`;
        }
    }

    /** The item `id` of the stack `key` as last sent, if it does `does`. */
    item(key: string, id: string): Item | null {
        if (this.#tiles.get(key)?.kind !== 'stack') return null;
        for (const page of [this.#pages.get(key), this.#folders.get(key)]) {
            const found = page?.items.find(i => i.id === id);
            if (found) return found;
        }
        return null;
    }

    #item(key: string, id: string, does: Item['does']): boolean {
        return this.item(key, id)?.does === does;
    }

    #folderShown(uri: string): boolean {
        for (const page of [...this.#pages.values(), ...this.#folders.values()]) {
            if (page.uri === uri || page.items.some(i => i.id === uri && i.does === 'folder')) return true;
        }
        return false;
    }
}
