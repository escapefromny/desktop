/**
 * One folder stack's live model: its folder read and sorted, kept in step
 * with the folder by a `Gio.FileMonitor` (flags NONE) whose events are
 * coalesced (`coalesce.ts`) into re-reads, and its state for the tile
 * (`folder-state.ts`). Listeners hear of every change that alters what a
 * tile or view shows.
 *
 * - The folder is read once at the start and again only on a coalesced
 *   flush (or a switch to Date Modified, whose times are not followed
 *   under other sorts); never when a stack is opened. Sort and order
 *   changes re-sort the last read.
 * - Missing or unreadable: the stack stays, empty, with its status; the
 *   monitor sees the folder come back (GLib watches a missing path for its
 *   creation) and the re-read recovers it. The folder itself deleted shows
 *   it missing at once.
 * - Thumbnails are looked up for the pile's items only, again on every
 *   read (one may have been made since) but not on a re-sort.
 * - `destroy()` cancels every read and lookup, the monitor and the
 *   coalescer's timers; a callback still on its way does nothing.
 */

import Gio from 'gi://Gio';

import type {Timer} from '../../cabbie/debounce.js';
import {glibTimer} from '../../cabbie/dbus.js';
import {STACK_PILE_ITEMS} from '../tuning.js';
import {type CoalescedChanges, FolderChangeCoalescer, monitorEventKind, type MonitorEventName} from './coalesce.js';
import type {StackEntry} from './entries.js';
import {type FolderItem, readErrorKind, readFolder, readFolderFacts, readThumbnail} from './folder-read.js';
import {
    baseName, type FolderEvent, type FolderState, type FolderStatus, initialState, isDimmed, nextState, stackLabel,
} from './folder-state.js';
import type {StackChoices} from './keys.js';
import {folderStackKey} from './placement.js';
import {arrangeStack, takeFirst} from './sort.js';

/** What a stack shows now: for its tile, and for the views (fan, grid, list) later. */
export interface StackSnapshot {
    kind: 'folder';
    /** The dock item key, `stack:<resolved path>`. */
    key: string;
    /** The folder, resolved and normalized. */
    path: string;
    /** The folder's display name (its base name until it has been read). */
    name: string;
    /** The hover label: the name, with why the folder cannot be shown when it cannot. */
    label: string;
    status: FolderStatus;
    dimmed: boolean;
    choices: StackChoices;
    /** The folder's shown files in the stack's order. */
    items: readonly FolderItem[];
    /** The folder's own icon (themed for XDG folders), or the theme's plain folder. */
    folderIcon: Gio.Icon;
    /** Cached thumbnail paths (or null) for the pile's items, by URI. */
    thumbnails: ReadonlyMap<string, string | null>;
}

const EVENT_NAMES = new Map<Gio.FileMonitorEvent, MonitorEventName>([
    [Gio.FileMonitorEvent.CHANGED, 'changed'],
    [Gio.FileMonitorEvent.CHANGES_DONE_HINT, 'changes-done-hint'],
    [Gio.FileMonitorEvent.DELETED, 'deleted'],
    [Gio.FileMonitorEvent.CREATED, 'created'],
    [Gio.FileMonitorEvent.ATTRIBUTE_CHANGED, 'attribute-changed'],
    [Gio.FileMonitorEvent.PRE_UNMOUNT, 'pre-unmount'],
    [Gio.FileMonitorEvent.UNMOUNTED, 'unmounted'],
    [Gio.FileMonitorEvent.MOVED, 'moved'],
    [Gio.FileMonitorEvent.RENAMED, 'renamed'],
    [Gio.FileMonitorEvent.MOVED_IN, 'moved-in'],
    [Gio.FileMonitorEvent.MOVED_OUT, 'moved-out'],
]);

const live = new Set<FolderStack>();
let readsStarted = 0;

/** Live stacks, monitors, timers and reads in this shell, and reads started: for the smoke's probe. */
export function stackCounts(): {stacks: number; monitors: number; timers: number; reading: number; reads: number} {
    let monitors = 0;
    let timers = 0;
    let reading = 0;
    for (const s of live) {
        const c = s.counts;
        monitors += c.monitors;
        timers += c.timers;
        reading += c.reading;
    }
    return {stacks: live.size, monitors, timers, reading, reads: readsStarted};
}

const sameChoices = (a: StackChoices, b: StackChoices) =>
    a.sort === b.sort && a.order === b.order && a.display === b.display && a.view === b.view;

export class FolderStack {
    readonly #file: Gio.File;
    readonly #kinds: Map<string, string>;
    readonly #log: (message: string) => void;
    readonly #listeners = new Set<() => void>();
    readonly #timers = new Set<number>();
    readonly #coalescer: FolderChangeCoalescer;
    #entry: StackEntry;
    #monitor: Gio.FileMonitor | null = null;
    #monitorId = 0;
    #state: FolderState<FolderItem> = initialState();
    #all: FolderItem[] = [];
    #name: string;
    #folderIcon: Gio.Icon = Gio.ThemedIcon.new('folder');
    /** The pile's thumbnails by URI, with the modification time they were looked up for. */
    #thumbnails = new Map<string, {modified: number; path: string | null}>();
    #reading: Gio.Cancellable | null = null;
    #looking: Gio.Cancellable | null = null;
    #destroyed = false;

    /** `kinds` caches content type descriptions across the dock's stacks. */
    constructor(entry: StackEntry, kinds: Map<string, string>, log: (message: string) => void) {
        this.#entry = entry;
        this.#kinds = kinds;
        this.#log = log;
        this.#name = baseName(entry.resolvedPath);
        this.#file = Gio.File.new_for_path(entry.resolvedPath);
        const timers = this.#timers;
        const timer: Timer = {
            schedule: (ms, callback) => {
                const handle: number = glibTimer.schedule(ms, () => {
                    timers.delete(handle);
                    callback();
                });
                timers.add(handle);
                return handle;
            },
            cancel: handle => {
                if (timers.delete(handle)) glibTimer.cancel(handle);
            },
        };
        this.#coalescer = new FolderChangeCoalescer(timer, c => this.#flushed(c), entry.sort === 'date-modified');
        live.add(this);
        try {
            this.#monitor = this.#file.monitor_directory(Gio.FileMonitorFlags.NONE, null);
            this.#monitorId = this.#monitor.connect('changed', (_m, file: Gio.File, _other, event: Gio.FileMonitorEvent) =>
                this.#event(file, event));
        } catch (e) {
            this.#log(`[escapefromny] dock: watching ${entry.resolvedPath} failed: ${e}`);
        }
        this.#read();
    }

    get key(): string {
        return folderStackKey(this.#entry.resolvedPath);
    }

    get snapshot(): StackSnapshot {
        const {resolvedPath, sort, order, display, view} = this.#entry;
        return {
            kind: 'folder',
            key: this.key,
            path: resolvedPath,
            name: this.#name,
            label: stackLabel(this.#name, this.#state.status),
            status: this.#state.status,
            dimmed: isDimmed(this.#state.status),
            choices: {sort, order, display, view},
            items: this.#state.items,
            folderIcon: this.#folderIcon,
            thumbnails: new Map([...this.#thumbnails].map(([uri, t]) => [uri, t.path])),
        };
    }

    /** The stack's monitor, timers and read in flight (0 or 1 each but timers). */
    get counts(): {monitors: number; timers: number; reading: number} {
        return {monitors: this.#monitor ? 1 : 0, timers: this.#timers.size, reading: this.#reading ? 1 : 0};
    }

    /** Calls `callback` after every change to the snapshot until the returned function is called. */
    watch(callback: () => void): () => void {
        if (this.#destroyed) return () => {};
        this.#listeners.add(callback);
        return () => this.#listeners.delete(callback);
    }

    /** The entry's choices changed (same folder). */
    update(entry: StackEntry): void {
        const old = this.#entry;
        this.#entry = entry;
        if (this.#destroyed || sameChoices(old, entry)) return;
        this.#coalescer.countContent = entry.sort === 'date-modified';
        if (entry.sort === 'date-modified' && old.sort !== 'date-modified') this.#read();
        else if ((entry.sort !== old.sort || entry.order !== old.order) && this.#state.status === 'ready') {
            this.#apply({kind: 'read', items: this.#all});
        } else {
            this.#emit();
        }
    }

    destroy(): void {
        if (this.#destroyed) return;
        this.#destroyed = true;
        this.#coalescer.destroy();
        this.#reading?.cancel();
        this.#reading = null;
        this.#looking?.cancel();
        this.#looking = null;
        if (this.#monitor) {
            this.#monitor.disconnect(this.#monitorId);
            this.#monitor.cancel();
            this.#monitor = null;
        }
        this.#listeners.clear();
        live.delete(this);
    }

    #event(file: Gio.File, event: Gio.FileMonitorEvent): void {
        const name = EVENT_NAMES.get(event);
        const kind = name && monitorEventKind(name, file.equal(this.#file));
        if (kind) this.#coalescer.event(kind);
    }

    #flushed(changes: CoalescedChanges): void {
        if (!changes.kinds.includes('folder-gone')) {
            this.#read();
            return;
        }
        this.#reading?.cancel();
        this.#reading = null;
        this.#apply({kind: 'gone'});
    }

    #read(): void {
        this.#reading?.cancel();
        const c = new Gio.Cancellable();
        this.#reading = c;
        readsStarted++;
        const facts = readFolderFacts(this.#file, c).catch(() => null);
        readFolder(this.#file, c, this.#kinds).then(async items => {
            const f = await facts;
            if (this.#reading !== c) return;
            this.#reading = null;
            if (f?.name) this.#name = f.name;
            if (f?.gicon) this.#folderIcon = f.gicon;
            this.#all = items;
            // Looked up again: a thumbnail may have been made since (by Files, say).
            this.#thumbnails.clear();
            this.#apply({kind: 'read', items});
        }, (e: unknown) => {
            if (this.#reading !== c) return;
            this.#reading = null;
            const error = readErrorKind(e);
            if (error === 'unreadable') this.#log(`[escapefromny] dock: reading ${this.#entry.resolvedPath}: ${e}`);
            this.#apply({kind: 'failed', error});
        }).catch(e => this.#log(`[escapefromny] dock: showing ${this.#entry.resolvedPath} failed: ${e}`));
    }

    /** A read's items are sorted here; the pile's thumbnails are looked up before listeners hear. */
    #apply(event: FolderEvent<FolderItem>): void {
        const {sort, order} = this.#entry;
        this.#state = nextState(this.#state, event.kind === 'read'
            ? {kind: 'read', items: arrangeStack(event.items, sort, order)}
            : event);
        this.#looking?.cancel();
        this.#looking = null;
        const pile = takeFirst(this.#state.items, STACK_PILE_ITEMS);
        const known = new Map(pile.flatMap(i => {
            const t = this.#thumbnails.get(i.uri);
            return t && t.modified === i.modified ? [[i.uri, t] as const] : [];
        }));
        const missing = pile.filter(i => !known.has(i.uri));
        this.#thumbnails = known;
        if (missing.length === 0) {
            this.#emit();
            return;
        }
        const c = new Gio.Cancellable();
        this.#looking = c;
        Promise.all(missing.map(i => readThumbnail(i.uri, c).then(path => [i.uri, {modified: i.modified, path}] as const))).then(found => {
            if (this.#looking !== c) return;
            this.#looking = null;
            this.#thumbnails = new Map([...known, ...found]);
            this.#emit();
        }, () => {
            // Cancelled: a newer state or teardown replaced this one.
        });
    }

    #emit(): void {
        for (const listener of [...this.#listeners]) {
            try {
                listener();
            } catch (e) {
                this.#log(`[escapefromny] dock: updating stack ${this.#entry.resolvedPath} failed: ${e}`);
            }
        }
    }
}
