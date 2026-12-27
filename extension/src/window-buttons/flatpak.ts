/**
 * The Flatpak global override that lets sandboxed GTK apps read our CSS.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * `overrides/global` is a GKeyFile; the IO layer reads and writes it with
 * GLib's own key-file code (see `Io.readKeyList`/`editKeyList`), so the
 * list we see and write is the one Flatpak sees. This module only decides:
 * from the user's `[Context] filesystems` list and our record, the new list
 * and record. We add `xdg-config/gtk-N.0:ro` only when nothing there
 * already grants (or denies) it, and record exactly what we added so
 * remove takes out that and nothing else.
 */

import {confirmPending, mergeFacts, NO_FACTS, oursIn, type FlatpakFacts, type FlatpakRecord} from './flatpak-record.js';
import type {KeyListEdit, KeyListView} from './io.js';
import type {Toolkit} from './shipped.js';

export {confirmPending, GROUP, KEY, type FlatpakFacts, type FlatpakRecord} from './flatpak-record.js';

export const OVERRIDES_PATH = ['flatpak', 'overrides', 'global'] as const;

export function entryFor(toolkit: Toolkit): string {
    return `xdg-config/${toolkit}:ro`;
}

/**
 * Flatpak puts only an explicit `xdg-config/<subdir>` into the app's own
 * config dir, where GTK reads; `home`, `host`, `~/.config` and a bare
 * `xdg-config` expose the host path, which GTK does not read. So only that
 * entry counts as a grant; a redundant entry of ours next to the others is
 * harmless.
 */
function grantingPaths(toolkit: Toolkit): string[] {
    return [`xdg-config/${toolkit}`];
}

/** Negations that take away the grant ours would add. */
function denyingPaths(toolkit: Toolkit): string[] {
    return [`xdg-config/${toolkit}`, 'xdg-config'];
}

function basePath(entry: string): string {
    const bare = entry.replace(/:(ro|rw|create)$/, '');
    return bare.length > 1 ? bare.replace(/\/+$/, '') : bare;
}

export type Grant = 'granted' | 'denied' | 'missing';

/**
 * Whether `entries` already grant our toolkit dir, deny it, or neither.
 * `entries` are the items exactly as GLib reads them, so as Flatpak sees
 * them: a grant counts only as written (`xdg-config/gtk-4.0 ` names another
 * dir to Flatpak, so ours is still added). A denial counts with spaces
 * trimmed: a visible attempt to deny is respected.
 */
export function grantFor(entries: readonly string[], toolkit: Toolkit): Grant {
    const denying = denyingPaths(toolkit);
    const denials = entries.map(e => e.trim()).filter(e => e.startsWith('!'));
    if (denials.some(d => denying.includes(basePath(d.slice(1))))) return 'denied';
    const granting = grantingPaths(toolkit);
    if (entries.some(e => granting.includes(basePath(e)))) return 'granted';
    return 'missing';
}

export interface FlatpakAdd {
    /** The new list to write, or `null` when nothing changes. */
    list: string[] | null;
    /** `prev` with this change taken as confirmed. */
    record: FlatpakRecord | null;
    /** Only what this change adds (no dirs); absent when nothing changes. */
    pending?: FlatpakFacts;
    /** Toolkits a `!` entry denies on purpose; we added nothing for them. */
    denied: Toolkit[];
}

/**
 * Adds our entry for each of `toolkits` that the list does not already
 * grant or deny, merging into `prev`. A toolkit `prev` already lists is
 * left alone: if the user took our entry out, that stands. `prev` is a
 * confirmed record (see `confirmPending`). `view` is `null` when the file
 * does not exist. Ours go after the user's entries, which stay as they are.
 */
export function addEntries(view: KeyListView | null, toolkits: readonly Toolkit[], prev: FlatpakRecord | null): FlatpakAdd {
    const existing = view?.list ?? [];
    const denied: Toolkit[] = [];
    const adds: string[] = [];
    for (const t of toolkits) {
        if (prev?.added.includes(entryFor(t))) continue;
        const grant = grantFor(existing, t);
        if (grant === 'denied') denied.push(t);
        if (grant === 'missing') adds.push(entryFor(t));
    }
    if (adds.length === 0) return {list: null, record: prev, denied};
    const pending: FlatpakFacts = {
        ...NO_FACTS,
        added: adds,
        createdFile: view === null,
        createdGroup: !view?.hasGroup,
        createdKey: view?.list == null,
    };
    return {list: [...existing, ...adds], record: mergeFacts(prev ?? NO_FACTS, pending), pending, denied};
}

export interface FlatpakRemove {
    /** The change to make, or `null` when nothing changes. */
    edit: KeyListEdit | null;
    /** The file is ours: delete it if the edit leaves it empty (and it is still a regular file). */
    deleteIfEmpty: boolean;
}

const NOTHING: FlatpakRemove = Object.freeze({edit: null, deleteIfEmpty: false});

/**
 * Takes out one occurrence of each entry `record` lists, then the key if
 * we created it and it is now empty, the group if we created it and it is
 * then empty, and the file if we created it and it is then empty. Entries
 * the user added, even equal ones beyond that one occurrence, stay. Of a
 * pending part, only the entries are taken out.
 */
export function removeEntries(view: KeyListView | null, recorded: FlatpakRecord): FlatpakRemove {
    if (view === null) return NOTHING;
    // A pending part counts only for its entries that are there; never for a key, group or file.
    const record = confirmPending(view.list, recorded);
    if (record === null) return NOTHING;
    const deleteIfEmpty = record.createdFile;
    if (view.list === null) {
        // No key: only a group of ours, left without keys, may go.
        if (!record.createdGroup || !view.hasGroup) return NOTHING;
        return {edit: {list: null, dropEmptyGroup: true}, deleteIfEmpty};
    }
    const gone = oursIn(view.list, record.added);
    const kept = view.list.filter((_, j) => !gone.has(j));
    const dropKey = record.createdKey && kept.length === 0;
    if (gone.size === 0 && !dropKey) return NOTHING;
    return {edit: {list: dropKey ? null : kept, dropEmptyGroup: record.createdGroup}, deleteIfEmpty};
}
