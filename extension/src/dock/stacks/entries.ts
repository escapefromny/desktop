/**
 * Reading `dock-stacks` (DK-40): the key's value, as gjs unpacks `aa{ss}`
 * (`settings.get_value(key).recursiveUnpack()`: an array of objects whose
 * values are strings), into the folder stacks the dock shows.
 *
 * - `path` is an absolute folder path or the token `xdg:download`, which
 *   resolves to the XDG download dir the caller passes in (pure code never
 *   reads the environment).
 * - A missing or unknown `sort`, `display` or `view` takes the folder's
 *   default (`folderDefaults`); a missing or unknown `order` takes the
 *   default of the entry's sort field (DK-41).
 * - Entries without a usable path (missing, empty, relative, an unknown
 *   token, or the download token while there is no download dir) and a
 *   second entry for a folder already listed are left out. They stay in the
 *   stored value: reading never rewrites the key.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import {
    DOWNLOAD_TOKEN, FIELD, folderDefaults, pick, SORT_FIELDS, SORT_ORDERS, defaultOrder, STACK_DISPLAYS, STACK_VIEWS,
    type StackChoices,
} from './keys.js';

/** One stored entry: field name to string value. Fields this code does not know are kept on write. */
export type RawStack = Readonly<Record<string, string>>;

/** What path resolution needs from the environment. */
export interface StackEnv {
    /** The XDG download dir (`GLib.get_user_special_dir(DIRECTORY_DOWNLOAD)`), or null when none is set. */
    downloadDir: string | null;
}

export interface StackEntry extends StackChoices {
    /** The path as stored: the token or the absolute path the user picked. */
    path: string;
    /** The folder the entry stands for, normalized (`normalizePath`). Unique among the entries read. */
    resolvedPath: string;
    /** The XDG download dir (token, or the same resolved path), which has its own defaults. */
    downloads: boolean;
    /** The entry's index in the stored array. */
    index: number;
}

/**
 * An absolute path with repeated and trailing slashes and `.` segments
 * removed, or null for anything else. `..` is kept as written: resolving
 * it by text would be wrong across symlinks.
 */
export function normalizePath(path: string): string | null {
    if (!path.startsWith('/')) return null;
    const parts = path.split('/').filter(p => p !== '' && p !== '.');
    return `/${parts.join('/')}`;
}

/**
 * The download dir the shell passes as `StackEnv.downloadDir` (DK-46):
 * GLib's XDG download dir (`special`), or `$HOME/Downloads` when GLib has
 * none (no entry in `user-dirs.dirs`), gives something that is not an
 * absolute path, or gives the home folder itself (xdg-user-dirs' way of
 * turning a folder off). So the default stack always has a folder (shown
 * missing if it does not exist), never the whole home folder.
 */
export function downloadDirFor(special: string | null, home: string): string {
    const dir = special === null ? null : normalizePath(special);
    const homeDir = normalizePath(home);
    if (dir !== null && dir !== homeDir && dir !== '/') return dir;
    return normalizePath(`${homeDir ?? ''}/Downloads`) ?? '/Downloads';
}

/** The folder a stored `path` stands for, normalized, or null when it names none. */
export function resolveStackPath(path: unknown, env: StackEnv): string | null {
    if (typeof path !== 'string') return null;
    if (path === DOWNLOAD_TOKEN) return env.downloadDir === null ? null : normalizePath(env.downloadDir);
    return normalizePath(path);
}

/** Whether `resolvedPath` is the XDG download dir. */
export function isDownloadDir(resolvedPath: string, env: StackEnv): boolean {
    if (env.downloadDir === null) return false;
    return normalizePath(env.downloadDir) === resolvedPath;
}

/** The value's entries as plain string dictionaries; anything else in the array reads as an empty entry. */
export function rawStacks(value: unknown): RawStack[] {
    if (!Array.isArray(value)) return [];
    return value.map(v => {
        const out: Record<string, string> = {};
        if (v === null || typeof v !== 'object' || Array.isArray(v)) return out;
        for (const [k, s] of Object.entries(v as Record<string, unknown>)) {
            if (typeof s === 'string') out[k] = s;
        }
        return out;
    });
}

/** One stored entry read on its own (no duplicate check), or null when its path names no folder. */
export function readEntry(raw: RawStack, index: number, env: StackEnv): StackEntry | null {
    const path = raw[FIELD.path];
    const resolvedPath = resolveStackPath(path, env);
    if (resolvedPath === null) return null;
    const downloads = path === DOWNLOAD_TOKEN || isDownloadDir(resolvedPath, env);
    const defaults = folderDefaults(downloads);
    const sort = pick(raw[FIELD.sort], SORT_FIELDS, defaults.sort);
    return {
        path,
        resolvedPath,
        downloads,
        index,
        sort,
        order: pick(raw[FIELD.order], SORT_ORDERS, defaultOrder(sort)),
        display: pick(raw[FIELD.display], STACK_DISPLAYS, defaults.display),
        view: pick(raw[FIELD.view], STACK_VIEWS, defaults.view),
    };
}

/** The folder stacks to show, in stored order, first entry per folder. */
export function parseStacks(value: unknown, env: StackEnv): StackEntry[] {
    const out: StackEntry[] = [];
    const seen = new Set<string>();
    rawStacks(value).forEach((raw, index) => {
        const entry = readEntry(raw, index, env);
        if (entry === null || seen.has(entry.resolvedPath)) return;
        seen.add(entry.resolvedPath);
        out.push(entry);
    });
    return out;
}

/** The entry shown for `resolvedPath`, or null. */
export function findStack(value: unknown, resolvedPath: string, env: StackEnv): StackEntry | null {
    return parseStacks(value, env).find(e => e.resolvedPath === resolvedPath) ?? null;
}
