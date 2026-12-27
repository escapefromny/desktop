/**
 * POSIX path helpers and symlink-chain resolution for the window buttons.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * The IO layer supplies `lstat`; tests pass an in-memory one.
 */

/** Joins path parts with `/`, collapsing duplicate separators. */
export function join(...parts: string[]): string {
    return parts.filter(p => p !== '').join('/').replace(/\/{2,}/g, '/');
}

/** The directory part of an absolute path (`/` for a top-level entry). */
export function dirname(path: string): string {
    const trimmed = path.length > 1 ? path.replace(/\/+$/, '') : path;
    const i = trimmed.lastIndexOf('/');
    if (i <= 0) return '/';
    return trimmed.slice(0, i);
}

/** The last component of a path. */
export function basename(path: string): string {
    const trimmed = path.replace(/\/+$/, '');
    return trimmed.slice(trimmed.lastIndexOf('/') + 1);
}

/** Collapses `.` and `..` components of an absolute path. */
export function normalize(path: string): string {
    const out: string[] = [];
    for (const part of path.split('/')) {
        if (part === '' || part === '.') continue;
        if (part === '..') out.pop();
        else out.push(part);
    }
    return '/' + out.join('/');
}

export type EntryKind = 'missing' | 'file' | 'dir' | 'symlink' | 'other';

export interface Lstat {
    kind: EntryKind;
    /** The link's target as stored, for `symlink`. */
    target?: string;
    /** Permission bits (`& 0o7777`), for `file`. */
    mode?: number;
}

/** A regular file without its owner-write bit: the user marked it read-only. */
export function isReadOnly(info: Lstat): boolean {
    return info.kind === 'file' && info.mode !== undefined && (info.mode & 0o200) === 0;
}

/** The longest symlink chain followed before giving up (Linux's limit). */
export const MAX_LINKS = 40;

export class DanglingLinkError extends Error {
    constructor(link: string, target: string) {
        super(`${link} is a symlink to ${target}, which does not exist`);
        this.name = 'DanglingLinkError';
    }
}

export class LinkLoopError extends Error {
    constructor(link: string) {
        super(`${link}: too many levels of symbolic links`);
        this.name = 'LinkLoopError';
    }
}

export interface Resolved {
    /** The path with every symlink in it (directories too) followed. */
    path: string;
    /** What is there; `missing` when nothing is (the path is where to create it). */
    kind: EntryKind;
}

/**
 * Follows every symlink in `path`, directories included, the way the
 * kernel would: a relative link target is taken from the link's real
 * directory, and chains are followed. Returns the real path of the entry,
 * or where it would be created when nothing is there. Throws
 * `DanglingLinkError` when a link points at nothing, `LinkLoopError` past
 * `MAX_LINKS` links.
 */
export function resolveLinks(path: string, lstat: (p: string) => Lstat): Resolved {
    return resolveWithin(normalize(path), lstat, {left: MAX_LINKS});
}

function resolveWithin(path: string, lstat: (p: string) => Lstat, budget: {left: number}): Resolved {
    if (path === '/') return {path, kind: 'dir'};
    const parent = resolveWithin(dirname(path), lstat, budget);
    const here = join(parent.path, basename(path));
    if (parent.kind === 'missing') return {path: here, kind: 'missing'};
    const info = lstat(here);
    if (info.kind !== 'symlink') return {path: here, kind: info.kind};
    if (--budget.left < 0) throw new LinkLoopError(path);
    const target = info.target ?? '';
    const next = normalize(target.startsWith('/') ? target : join(parent.path, target));
    const resolved = resolveWithin(next, lstat, budget);
    if (resolved.kind === 'missing') throw new DanglingLinkError(here, resolved.path);
    return resolved;
}
