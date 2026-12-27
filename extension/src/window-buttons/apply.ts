/**
 * Turning the window buttons on: copy our CSS and glyphs, add the import
 * line, grant Flatpak apps read access, set the button layout, record it.
 *
 * Pure logic over an injected `Io`: no `gi://` imports, so it runs under
 * the Node unit tests. Idempotent: running it again (a reconcile) changes
 * nothing that is already in place, and never overrides a layout the user
 * chose since. A failure in one step is logged and the rest still runs.
 * A change outside our own files (Flatpak, layout) is recorded in the
 * state before it is made; if it cannot be recorded it is not made. That
 * change stays `pending` until it is confirmed, and a pending change is
 * checked again on the next apply, never trusted. (For Flatpak only this
 * run's additions are pending; what earlier runs confirmed stays as it is.)
 * A `gtk-N.0` dir or `gtk.css` we create is recorded before it is created.
 */

import {addEntries, confirmPending, GROUP, KEY, OVERRIDES_PATH, type FlatpakRecord} from './flatpak.js';
import {confirmedFacts, mergeFacts, NO_FACTS, uniqueDirs} from './flatpak-record.js';
import {insertImport} from './gtk-css.js';
import type {Io} from './io.js';
import {layoutOnApply} from './layout.js';
import {dirname, isReadOnly, join, resolveLinks, type Resolved} from './paths.js';
import {openRecord, saveRecord, type Recorder} from './record.js';
import {attempt, note, type Outcome} from './report.js';
import {OUR_DIR, SHIPPED_DIR, SHIPPED_FILES, TOOLKITS, type Toolkit} from './shipped.js';
import type {ToolkitRecord} from './state.js';

export type {Outcome} from './report.js';

interface Target {
    dir: Resolved;
    css: Resolved;
    /** Our `escapefromny/` dir in it. */
    ours: string;
}

/**
 * Whether our dir at `ours` is there; throws unless it is a real directory
 * or nothing (a link, even to a directory, is never written through).
 */
function ourDirExists(io: Io, ours: string): boolean {
    const kind = io.lstat(ours).kind;
    if (kind === 'missing') return false;
    if (kind !== 'dir') throw new Error(`${ours} is a ${kind}, not a directory; leaving it alone`);
    return true;
}

/** Where a toolkit's dir, `gtk.css` and our dir really are; throws for a dangling link or a wrong kind. */
export function locate(io: Io, toolkit: Toolkit): Target {
    const lstat = (p: string) => io.lstat(p);
    const dir = resolveLinks(join(io.configDir, toolkit), lstat);
    if (dir.kind !== 'dir' && dir.kind !== 'missing') throw new Error(`${dir.path} is not a directory`);
    const css = resolveLinks(join(dir.path, 'gtk.css'), lstat);
    if (css.kind !== 'file' && css.kind !== 'missing') throw new Error(`${css.path} is not a file`);
    const ours = join(dir.path, OUR_DIR);
    ourDirExists(io, ours);
    return {dir, css, ours};
}

/** Whether `dst` already holds exactly what `src` does (then it is not rewritten). */
function sameContents(io: Io, src: string, dst: string): boolean {
    if (io.lstat(dst).kind !== 'file') return false;
    try {
        return io.readText(dst) === io.readText(src);
    } catch {
        return false;
    }
}

/** The directories `makeDir(dir)` would create, deepest first. */
function missingDirs(io: Io, dir: string): string[] {
    const out: string[] = [];
    for (let d = dir; d !== '/' && io.lstat(d).kind === 'missing'; d = dirname(d)) out.push(d);
    return out;
}

let flatpakNoted = false;

function applyFlatpak(io: Io, errors: string[], rec: Recorder, imported: Toolkit[]): void {
    // The record this step builds on; a pending part is first checked against the file.
    let prev = rec.prev.flatpak;
    let pendingDirs: string[] = [];
    const done = attempt(io, errors, 'flatpak overrides', () => {
        const file = resolveLinks(join(io.dataDir, ...OVERRIDES_PATH), p => io.lstat(p));
        const text = file.kind === 'missing' ? null : io.readText(file.path);
        // A file (or value) GLib cannot read throws here, before anything is recorded or changed.
        const view = text === null ? null : io.readKeyList(text, GROUP, KEY);
        if (prev) prev = confirmPending(view?.list ?? null, prev);
        const result = addEntries(view, imported, prev);
        for (const t of result.denied) note(io, `flatpak overrides deny ${t}; not granting it`);
        rec.next.flatpak = result.record;
        if (result.list === null) return;
        const out = io.editKeyList(text, GROUP, KEY, {list: result.list, dropEmptyGroup: false});

        pendingDirs = text === null ? missingDirs(io, dirname(file.path)) : [];
        // Saved apart from what is confirmed, so a failure cannot cast doubt on that.
        const pending = {...result.pending!, createdDirs: pendingDirs};
        const base = confirmedFacts(prev ?? NO_FACTS);
        rec.next.flatpak = {...base, pending};
        if (!saveRecord(io, errors, rec, 'flatpak overrides: recording them')) {
            rec.next.flatpak = rec.prev.flatpak;
            note(io, 'flatpak overrides: not changed, because the change could not be recorded');
            return;
        }
        if (pendingDirs.length > 0) io.makeDir(dirname(file.path));
        io.writeText(file.path, out);
        rec.next.flatpak = mergeFacts(base, pending);
    });
    if (!done) keepCreatedDirs(io, rec, prev, pendingDirs);
}

/** After a failed overrides write: drop the pending entries, keep the dirs it did create. */
function keepCreatedDirs(io: Io, rec: Recorder, prev: FlatpakRecord | null, pending: string[]): void {
    let made: string[] = [];
    try {
        made = pending.filter(d => io.lstat(d).kind === 'dir');
    } catch {
        // Not knowing, we claim none.
    }
    if (made.length === 0) {
        rec.next.flatpak = prev;
        return;
    }
    const base = prev ?? NO_FACTS;
    rec.next.flatpak = {...base, createdDirs: uniqueDirs(base.createdDirs, made)};
}

function applyLayout(io: Io, errors: string[], rec: Recorder): void {
    attempt(io, errors, 'button-layout', () => {
        const prev = rec.prev.layout;
        const decision = layoutOnApply(prev, io.getLayout());
        if (decision.record === prev) return;
        // Nothing to write: the record is right as it is (a pending one confirmed).
        rec.next.layout = decision.record;
        if (decision.write === null) return;
        rec.next.layout = {...decision.record, pending: true};
        if (!saveRecord(io, errors, rec, 'button-layout: recording it')) {
            rec.next.layout = prev;
            note(io, 'button-layout: not changed, because the change could not be recorded');
            return;
        }
        try {
            io.setLayout(decision.write);
        } catch (e) {
            rec.next.layout = prev;
            throw e;
        }
        rec.next.layout = decision.record;
    });
}

/** The flags each toolkit had before this run set new ones (`undefined`: no record). */
type Before = Map<Toolkit, ToolkitRecord | undefined>;

/**
 * Records the `gtk-N.0` dir and `gtk.css` that installing will create
 * before any is created, so remove can always clean them up (it deletes
 * them only while they are empty of anything but our line). If that cannot
 * be saved, a toolkit that would create something is not installed.
 */
function recordCreations(io: Io, errors: string[], rec: Recorder, targets: Map<Toolkit, Target>): Before {
    const before: Before = new Map();
    for (const [t, {dir, css}] of targets) {
        const old = rec.next.toolkits[t];
        const record = {
            createdCss: (old?.createdCss ?? false) || css.kind === 'missing',
            createdDir: (old?.createdDir ?? false) || dir.kind === 'missing',
        };
        rec.next.toolkits[t] = record;
        if (record.createdCss !== (old?.createdCss ?? false) || record.createdDir !== (old?.createdDir ?? false)) {
            before.set(t, old);
        }
    }
    if (before.size === 0 || saveRecord(io, errors, rec, 'recording the files we create')) return before;
    for (const [t, old] of before) {
        if (old) rec.next.toolkits[t] = old;
        else delete rec.next.toolkits[t];
        targets.delete(t);
        note(io, `${t}: not installed, because what it would create could not be recorded`);
    }
    return new Map();
}

/** A creation recorded by `recordCreations` that did not happen is not ours: its flag goes back. */
function settleCreations(io: Io, rec: Recorder, targets: Map<Toolkit, Target>, before: Before): void {
    for (const [t, old] of before) {
        const record = rec.next.toolkits[t]!;
        const {dir, css} = targets.get(t)!;
        try {
            if (!old?.createdDir && io.lstat(dir.path).kind === 'missing') record.createdDir = false;
            if (!old?.createdCss && io.lstat(css.path).kind === 'missing') record.createdCss = false;
        } catch {
            // Not knowing, the flags stay: remove deletes only what is there and empty.
        }
    }
}

/** Applies everything; `extensionDir` holds the shipped `window-buttons/` tree. */
export function apply(io: Io, extensionDir: string): Outcome {
    const errors: string[] = [];
    const rec = openRecord(io, errors);

    const targets = new Map<Toolkit, Target>();
    for (const t of TOOLKITS) {
        attempt(io, errors, `${t}: skipped`, () => targets.set(t, locate(io, t)));
    }
    for (const t of [...targets.keys()]) {
        // Before anything is created or recorded: without our files there is nothing to install.
        const ok = attempt(io, errors, `${t}: copying our files`, () => {
            for (const name of SHIPPED_FILES[t]) {
                const src = join(extensionDir, SHIPPED_DIR, t, name);
                if (io.lstat(src).kind !== 'file') throw new Error(`our file ${src} is missing`);
            }
        });
        if (!ok) targets.delete(t);
    }
    const fresh = recordCreations(io, errors, rec, targets);

    // Our files.
    const copied: Toolkit[] = [];
    for (const [t, {dir, ours}] of targets) {
        attempt(io, errors, `${t}: copying our files`, () => {
            if (dir.kind === 'missing') io.makeDir(dir.path);
            if (!ourDirExists(io, ours)) io.makeDir(ours);
            for (const name of SHIPPED_FILES[t]) {
                const src = join(extensionDir, SHIPPED_DIR, t, name);
                const dst = join(ours, name);
                if (!sameContents(io, src, dst)) io.copyFile(src, dst);
            }
            copied.push(t);
        });
    }

    // The import lines.
    const imported: Toolkit[] = [];
    for (const t of copied) {
        const {css} = targets.get(t)!;
        attempt(io, errors, `${t}: adding the import to ${css.path}`, () => {
            const text = css.kind === 'missing' ? null : io.readText(css.path);
            const edit = insertImport(text);
            if (edit.changed) {
                if (isReadOnly(io.lstat(css.path))) throw new Error('it is read-only; leaving it alone');
                io.writeText(css.path, edit.text);
            }
            imported.push(t);
        });
    }
    settleCreations(io, rec, targets, fresh);

    // Flatpak.
    if (!io.hasFlatpak()) {
        if (!flatpakNoted) note(io, 'flatpak is not installed; leaving its overrides alone');
        flatpakNoted = true;
    } else if (imported.length > 0) {
        applyFlatpak(io, errors, rec, imported);
    }

    // The button layout, only alongside our stylesheet.
    if (imported.length > 0) applyLayout(io, errors, rec);
    else note(io, 'no toolkit has our stylesheet; leaving button-layout alone');

    saveRecord(io, errors, rec, 'writing the state');
    return {errors};
}

/** Lets tests see the once-only Flatpak note again. */
export function resetNotes(): void {
    flatpakNoted = false;
}
