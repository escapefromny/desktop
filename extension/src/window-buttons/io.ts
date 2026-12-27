/**
 * The IO the window buttons need, as an interface, and the state-file
 * helpers built on it.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests
 * with an in-memory `Io`. The extension and the reset use the Gio one
 * (`gio-io.ts`).
 */

import {join, type Lstat} from './paths.js';
import {STATE_DIR, STATE_FILE} from './shipped.js';
import {isEmptyState, parseState, serializeState, type Loaded, type State} from './state.js';

/** One list key of a key file, as GLib's key-file code reads it. */
export interface KeyListView {
    /** Whether the group exists (duplicate groups count as one, as GLib merges them). */
    hasGroup: boolean;
    /** The key's items, unescaped; `null` when the group or the key is missing. */
    list: string[] | null;
}

/** A change to one list key of a key file. */
export interface KeyListEdit {
    /** The new items, or `null` to delete the key. */
    list: string[] | null;
    /** Then delete the group too, if it has neither keys nor comments left. */
    dropEmptyGroup: boolean;
}

export interface Io {
    /** `GLib.get_user_config_dir()`, `get_user_data_dir()`, `get_user_state_dir()`. */
    readonly configDir: string;
    readonly dataDir: string;
    readonly stateDir: string;
    /** What is at `path`, without following a final symlink. */
    lstat(path: string): Lstat;
    /** UTF-8 text of a regular file (a BOM kept as U+FEFF), or `null` if there is none. */
    readText(path: string): string | null;
    /**
     * Replaces `path` (a regular file or nothing; never a symlink) with
     * `text` durably: a temp file in the same directory, flushed to disk,
     * then renamed over it, keeping the old file's mode.
     */
    writeText(path: string, text: string): void;
    /** Renames `src` to `dst`, replacing `dst`. */
    moveFile(src: string, dst: string): void;
    /** Creates a directory and any missing parents. */
    makeDir(path: string): void;
    /** Deletes a file, a symlink or an empty directory. */
    deleteFile(path: string): void;
    /** Names in a directory. */
    listDir(path: string): string[];
    /** Copies a file over `dst`. */
    copyFile(src: string, dst: string): void;
    /** `org.gnome.desktop.wm.preferences button-layout`. */
    getLayout(): string;
    setLayout(value: string): void;
    /**
     * `[group] key` of key-file `text`, read by GLib's key-file code. Throws
     * when the text, or that key's value, does not parse.
     */
    readKeyList(text: string, group: string, key: string): KeyListView;
    /**
     * `text` (`null`: a new, empty key file) with `edit` made to `[group]
     * key`, as GLib's key-file code writes it: comments and every other
     * group and key are kept, in GLib's normalized form. Throws when the
     * text does not parse.
     */
    editKeyList(text: string | null, group: string, key: string, edit: KeyListEdit): string;
    /** Whether `flatpak` is on PATH. */
    hasFlatpak(): boolean;
    log(message: string): void;
}

export function statePath(io: Io): string {
    return join(io.stateDir, STATE_DIR, STATE_FILE);
}

/** Whether a state file exists (readable or not). */
export function hasState(io: Io): boolean {
    return io.lstat(statePath(io)).kind !== 'missing';
}

/** The state record plus the text it was read from (to skip identical writes). */
export type StoredState = Loaded & {text: string | null};

/** Reads the state; one that cannot be read at all counts as corrupt. */
export function loadState(io: Io): StoredState {
    let text: string | null;
    try {
        text = io.readText(statePath(io));
    } catch (e) {
        const loaded = parseState('');
        return {...loaded, status: 'corrupt', reason: `unreadable (${e})`, text: null};
    }
    return {...parseState(text), text};
}

/**
 * Writes `state` if it differs from `before`, the text on disk. When
 * nothing is recorded it deletes the file instead, and our state directory
 * if that is then empty. Returns the text now on disk (`null`: no file).
 */
export function storeState(io: Io, state: State, before: string | null): string | null {
    const path = statePath(io);
    if (isEmptyState(state)) {
        if (io.lstat(path).kind !== 'missing') io.deleteFile(path);
        const dir = join(io.stateDir, STATE_DIR);
        if (io.lstat(dir).kind === 'dir' && io.listDir(dir).length === 0) io.deleteFile(dir);
        return null;
    }
    const text = serializeState(state);
    if (text === before) return text;
    io.makeDir(join(io.stateDir, STATE_DIR));
    io.writeText(path, text);
    return text;
}

export function cloneState(state: State): State {
    return JSON.parse(JSON.stringify(state)) as State;
}
