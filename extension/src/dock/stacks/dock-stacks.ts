/**
 * The dock's folder stacks and Applications stack, headless:
 *
 *   sync(entries, apps)      reconciles live `FolderStack`s and `ApplicationsStack`
 *   stack(key)               the stack's current snapshot (status, label, choices, sorted items)
 *   watch(key, cb)           hears of every change until the returned function runs
 *   activate(key, item)      opens a file or launches an app and closes the overview
 *   readSubfolder(key, uri)  reads and sorts a subfolder inside a folder stack
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import type Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {openUri} from '../gio-async.js';
import {applicationsStep} from './apps-model.js';
import {type ApplicationsSnapshot, ApplicationsStack, type AppStackItem} from './apps-stack.js';
import {downloadDirFor, parseStacks, type StackEntry, type StackEnv} from './entries.js';
import {type FolderItem, readFolder} from './folder-read.js';
import {FolderStack, type StackSnapshot} from './folder-stack.js';
import {type ApplicationsStackConfig, STACKS_KEY} from './keys.js';
import {APPLICATIONS_STACK_KEY, folderStackKey, type StackFacts} from './placement.js';
import {arrangeStack} from './sort.js';

/** Any stack's snapshot: a folder stack's or the Applications stack's. */
export type DockStackSnapshot = StackSnapshot | ApplicationsSnapshot;
/** One item of a stack, as the host sends and opens it. */
export type StackViewItem = FolderItem | AppStackItem;

/** An app (the Applications stack's), not a file. */
export function isAppItem(item: StackViewItem): item is AppStackItem {
    return 'app' in item && !('uri' in item);
}

/** The URI a file item opens: a symlink's target (resolved against its folder), else the item's own. */
export function openedUri(item: FolderItem): string {
    if (!item.symlink || !item.target) return item.uri;
    return Gio.File.new_for_uri(item.uri).get_parent()?.resolve_relative_path(item.target).get_uri() ?? item.uri;
}

/** What the `xdg:download` token resolves to here. */
export function stackEnv(): StackEnv {
    return {downloadDir: downloadDirFor(GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_DOWNLOAD), GLib.get_home_dir())};
}

/** The folder stacks the settings list now, with the `xdg:download` token resolved. */
export function readStackEntries(settings: Gio.Settings): StackEntry[] {
    return parseStacks(settings.get_value(STACKS_KEY).recursiveUnpack(), stackEnv());
}

export class DockStacks {
    readonly #log: (message: string) => void;
    readonly #stacks = new Map<string, FolderStack>();
    readonly #kinds = new Map<string, string>();
    readonly #launched: (app: Shell.App) => void;
    #apps: ApplicationsStack | null = null;
    #destroyed = false;

    /** `launched` hears of an app a stack launched (for the opening bounce). */
    constructor(log: (message: string) => void, launched: (app: Shell.App) => void = () => {}) {
        this.#log = log;
        this.#launched = launched;
    }

    /**
     * Makes the stacks match `entries`: new folders get a stack, removed
     * ones are torn down, the others take their new choices. Returns what
     * the dock places (`StackFacts`).
     */
    sync(entries: readonly StackEntry[], apps: ApplicationsStackConfig): StackFacts {
        if (this.#destroyed) return {applications: false, folders: []};
        const keep = new Set<string>();
        for (const entry of entries) {
            const key = folderStackKey(entry.resolvedPath);
            keep.add(key);
            const known = this.#stacks.get(key);
            if (known) {
                known.update(entry);
                continue;
            }
            this.#stacks.set(key, new FolderStack(entry, this.#kinds, this.#log));
        }
        for (const [key, stack] of this.#stacks) {
            if (keep.has(key)) continue;
            stack.destroy();
            this.#stacks.delete(key);
        }
        this.#syncApplications(apps);
        return {applications: this.#apps !== null, folders: entries};
    }

    stack(key: string): DockStackSnapshot | null {
        if (key === APPLICATIONS_STACK_KEY) return this.#apps?.snapshot ?? null;
        return this.#stacks.get(key)?.snapshot ?? null;
    }

    watch(key: string, callback: () => void): () => void {
        if (key === APPLICATIONS_STACK_KEY) return this.#apps?.watch(callback) ?? (() => {});
        return this.#stacks.get(key)?.watch(callback) ?? (() => {});
    }

    /** Opens `item` of the stack `key`. Never throws: failures go to the log. */
    activate(key: string, item: StackViewItem): void {
        try {
            if (key === APPLICATIONS_STACK_KEY) {
                if (isAppItem(item)) this.#apps?.activate(item, this.#launched);
                return;
            }
            if (!this.#stacks.has(key) || isAppItem(item)) return;
            openUri(openedUri(item), this.#log);
            Main.overview.hide();
        } catch (e) {
            this.#log(`[escapefromny] dock: opening an item of ${key} failed: ${e}`);
        }
    }

    /**
     * The shown items of the folder `uri` (inside the folder stack `key`),
     * in the stack's order, read now with the stack's attributes and
     * filters. Rejects with the GIO error (or when there is no such stack).
     */
    readSubfolder(key: string, uri: string, cancellable: Gio.Cancellable): Promise<FolderItem[]> {
        const stack = this.#stacks.get(key);
        if (!stack) return Promise.reject(new Error(`no folder stack ${key}`));
        const {sort, order} = stack.snapshot.choices;
        return readFolder(Gio.File.new_for_uri(uri), cancellable, this.#kinds).then(items => arrangeStack(items, sort, order));
    }

    destroy(): void {
        this.#destroyed = true;
        for (const stack of this.#stacks.values()) stack.destroy();
        this.#stacks.clear();
        this.#kinds.clear();
        this.#apps?.destroy();
        this.#apps = null;
    }

    #syncApplications(config: ApplicationsStackConfig): void {
        switch (applicationsStep(this.#apps !== null, config.show)) {
        case 'make':
            this.#apps = new ApplicationsStack(config, this.#log);
            break;
        case 'keep':
            this.#apps?.update(config);
            break;
        case 'drop':
            this.#apps?.destroy();
            this.#apps = null;
            break;
        case 'none':
            break;
        }
    }
}
