// An in-memory filesystem and settings behind the window buttons' `Io`,
// so apply/remove run in the node tests without touching a disk.

import type {Io, KeyListEdit, KeyListView} from '../src/window-buttons/io.js';
import {basename, dirname, normalize, type Lstat} from '../src/window-buttons/paths.js';
import {SHIPPED_FILES, TOOLKITS} from '../src/window-buttons/shipped.js';
import {editKeyList, readKeyList} from './window-buttons-fake-keyfile.js';

export type Entry =
    | {kind: 'file'; text: string; mode: number}
    | {kind: 'dir'}
    | {kind: 'symlink'; target: string};

export const HOME = '/home/u';
export const CONFIG = `${HOME}/.config`;
export const DATA = `${HOME}/.local/share`;
export const STATE = `${HOME}/.local/state`;
export const EXT = '/ext';
export const OVERRIDES = `${DATA}/flatpak/overrides/global`;
export const STATE_PATH = `${STATE}/escapefromny/window-buttons.json`;
export const DEFAULT_LAYOUT = 'appmenu:minimize,maximize,close';

export class FakeIo implements Io {
    readonly configDir = CONFIG;
    readonly dataDir = DATA;
    readonly stateDir = STATE;
    readonly entries = new Map<string, Entry>([['/', {kind: 'dir'}]]);
    layout = DEFAULT_LAYOUT;
    layoutWrites: string[] = [];
    flatpak = true;
    logs: string[] = [];
    /** Every mutation, as `op path`. */
    ops: string[] = [];
    /** `op path` pairs (or `op` alone) that throw. */
    failures = new Set<string>();

    constructor() {
        for (const t of TOOLKITS) {
            for (const name of SHIPPED_FILES[t]) this.putFile(`${EXT}/window-buttons/${t}/${name}`, `${t}/${name}`);
        }
        for (const dir of [CONFIG, DATA, STATE]) this.mkdirs(dir);
    }

    // -- Test setup -----------------------------------------------------

    mkdirs(path: string): void {
        let at = '';
        for (const part of normalize(path).split('/').filter(Boolean)) {
            at += '/' + part;
            if (!this.entries.has(at)) this.entries.set(at, {kind: 'dir'});
        }
    }

    putFile(path: string, text: string, mode = 0o644): void {
        this.mkdirs(dirname(path));
        this.entries.set(normalize(path), {kind: 'file', text, mode});
    }

    putLink(path: string, target: string): void {
        this.mkdirs(dirname(path));
        this.entries.set(normalize(path), {kind: 'symlink', target});
    }

    text(path: string): string | null {
        const e = this.entries.get(normalize(path));
        return e?.kind === 'file' ? e.text : null;
    }

    has(path: string): boolean {
        return this.entries.has(normalize(path));
    }

    snapshot(): string {
        return JSON.stringify([...this.entries].sort(([a], [b]) => a.localeCompare(b)));
    }

    // -- Io -------------------------------------------------------------

    #check(op: string, path: string): void {
        if (this.failures.has(`${op} ${path}`) || this.failures.has(op)) throw new Error(`${op} ${path} failed`);
    }

    #needDir(path: string): void {
        if (this.entries.get(dirname(path))?.kind !== 'dir') throw new Error(`no directory ${dirname(path)}`);
    }

    lstat(path: string): Lstat {
        this.#check('lstat', path);
        const e = this.entries.get(normalize(path));
        if (!e) return {kind: 'missing'};
        if (e.kind === 'symlink') return {kind: 'symlink', target: e.target};
        return e.kind === 'file' ? {kind: 'file', mode: e.mode} : {kind: e.kind};
    }

    readText(path: string): string | null {
        this.#check('read', path);
        const e = this.entries.get(normalize(path));
        if (!e) return null;
        if (e.kind !== 'file') throw new Error(`${path} is not a file`);
        return e.text;
    }

    writeText(path: string, text: string): void {
        this.#check('write', path);
        const e = this.entries.get(path);
        if (e && e.kind !== 'file') throw new Error(`write over ${e.kind} ${path}`);
        this.#needDir(path);
        this.entries.set(path, {kind: 'file', text, mode: e?.kind === 'file' ? e.mode : 0o644});
        this.ops.push(`write ${path}`);
    }

    makeDir(path: string): void {
        this.#check('mkdir', path);
        // As the Gio layer: anything already at `path` itself (a link or a
        // file too) is EXISTS, which it ignores.
        if (this.entries.has(path)) return;
        let at = '';
        for (const part of path.split('/').filter(Boolean)) {
            at += '/' + part;
            const e = this.entries.get(at);
            if (e && e.kind !== 'dir') throw new Error(`${at} is a ${e.kind}`);
            if (!e) {
                this.entries.set(at, {kind: 'dir'});
                this.ops.push(`mkdir ${at}`);
            }
        }
    }

    deleteFile(path: string): void {
        this.#check('delete', path);
        const e = this.entries.get(path);
        if (!e) throw new Error(`no ${path}`);
        if (e.kind === 'dir' && this.listDir(path).length > 0) throw new Error(`${path} is not empty`);
        this.entries.delete(path);
        this.ops.push(`delete ${path}`);
    }

    moveFile(src: string, dst: string): void {
        this.#check('move', src);
        const e = this.entries.get(src);
        if (!e) throw new Error(`no ${src}`);
        if (this.entries.get(dst)?.kind === 'dir') throw new Error(`${dst} is a directory`);
        this.#needDir(dst);
        this.entries.delete(src);
        this.entries.set(dst, e);
        this.ops.push(`move ${src} ${dst}`);
    }

    listDir(path: string): string[] {
        this.#check('list', path);
        if (this.entries.get(path)?.kind !== 'dir') throw new Error(`${path} is not a directory`);
        const prefix = path === '/' ? '/' : path + '/';
        return [...this.entries.keys()]
            .filter(p => p.startsWith(prefix) && p !== path && !p.slice(prefix.length).includes('/'))
            .map(p => basename(p));
    }

    copyFile(src: string, dst: string): void {
        this.#check('copy', dst);
        const e = this.entries.get(src);
        if (e?.kind !== 'file') throw new Error(`no file ${src}`);
        this.#needDir(dst);
        this.entries.set(dst, {kind: 'file', text: e.text, mode: e.mode});
        this.ops.push(`copy ${dst}`);
    }

    getLayout(): string {
        this.#check('getLayout', '');
        return this.layout;
    }

    setLayout(value: string): void {
        this.#check('setLayout', '');
        this.layout = value;
        this.layoutWrites.push(value);
        this.ops.push(`setLayout ${value}`);
    }

    readKeyList(text: string, group: string, key: string): KeyListView {
        this.#check('readKeyList', '');
        return readKeyList(text, group, key);
    }

    editKeyList(text: string | null, group: string, key: string, edit: KeyListEdit): string {
        this.#check('editKeyList', '');
        return editKeyList(text, group, key, edit);
    }

    hasFlatpak(): boolean {
        return this.flatpak;
    }

    log(message: string): void {
        this.logs.push(message);
    }
}

/** Lets the first `n` state writes through; every later one fails (a full disk). */
export class StateWritesFailAfter extends FakeIo {
    writes = 0;
    constructor(public n = Infinity) {
        super();
    }
    writeText(path: string, text: string): void {
        if (path === STATE_PATH && ++this.writes > this.n) throw new Error('disk full');
        super.writeText(path, text);
    }
    /** From now on, `n` more state writes go through and the rest fail. */
    failAfter(n: number): void {
        this.writes = 0;
        this.n = n;
    }
    heal(): void {
        this.writes = -Infinity;
        this.failures.clear();
    }
}

/** Settings with one boolean per key and `changed::key` signals. */
export class FakeSettings {
    values = new Map<string, boolean>();
    handlers = new Map<number, {signal: string; callback: () => void}>();
    #next = 1;
    failConnect = false;
    failGet = false;

    get_boolean(key: string): boolean {
        if (this.failGet) throw new Error('get_boolean failed');
        return this.values.get(key) ?? false;
    }

    set(key: string, value: boolean): void {
        this.values.set(key, value);
        for (const h of [...this.handlers.values()]) if (h.signal === `changed::${key}`) h.callback();
    }

    connect(signal: string, callback: () => void): number {
        if (this.failConnect) throw new Error('connect failed');
        const id = this.#next++;
        this.handlers.set(id, {signal, callback});
        return id;
    }

    disconnect(id: number): void {
        if (!this.handlers.delete(id)) throw new Error(`no handler ${id}`);
    }
}
