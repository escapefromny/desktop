/**
 * Turning the window buttons off: undo, in reverse order, exactly what the
 * state record says apply did.
 *
 * Pure logic over an injected `Io`: no `gi://` imports, so it runs under
 * the Node unit tests. Without a readable record (missing, or unreadable
 * and moved aside) it still takes out the import lines (known by their
 * exact text) and our shipped files, but leaves the layout and the Flatpak
 * overrides alone and deletes no `gtk.css` or directory: it cannot know
 * what we added. A step that fails keeps its part of the record so a rerun
 * can finish it. The pending part of a Flatpak record (its write never
 * confirmed) takes out only its entries that are there and deletes no key,
 * group or file it lists; the confirmed part is undone as recorded.
 */

import {GROUP, KEY, OVERRIDES_PATH, removeEntries, type FlatpakRecord} from './flatpak.js';
import {allDirs} from './flatpak-record.js';
import {isEmptyCss, removeImport} from './gtk-css.js';
import type {Io} from './io.js';
import {layoutOnRemove} from './layout.js';
import {DanglingLinkError, isReadOnly, join, resolveLinks, type Resolved} from './paths.js';
import {openRecord, saveRecord} from './record.js';
import {attempt, note, type Outcome} from './report.js';
import {OUR_DIR, SHIPPED_FILES, TOOLKITS, type Toolkit} from './shipped.js';
import type {ToolkitRecord} from './state.js';

/** Resolves `path`; a dangling link is noted and gives `null` (nothing of ours is there). */
function reach(io: Io, path: string, why: string): Resolved | null {
    try {
        return resolveLinks(path, p => io.lstat(p));
    } catch (e) {
        if (!(e instanceof DanglingLinkError)) throw e;
        note(io, `${e.message}; ${why}`);
        return null;
    }
}

function removeLine(io: Io, dir: Resolved, record: ToolkitRecord | undefined): void {
    const css = reach(io, join(dir.path, 'gtk.css'), 'no import line to remove there');
    if (!css || css.kind === 'missing') return;
    if (css.kind !== 'file') throw new Error(`${css.path} is not a file`);
    const text = io.readText(css.path) ?? '';
    const edit = removeImport(text);
    if (!edit.changed) return;
    if (isReadOnly(io.lstat(css.path))) {
        throw new Error(`${css.path} is read-only; make it writable and run this again to take out our line`);
    }
    const link = join(dir.path, 'gtk.css');
    // Only a regular file we created is ours to delete; a link the user
    // put there since is theirs.
    if (record?.createdCss && isEmptyCss(edit.text) && io.lstat(link).kind === 'file') {
        io.deleteFile(link);
    } else {
        io.writeText(css.path, edit.text);
    }
}

function removeToolkit(io: Io, t: Toolkit, record: ToolkitRecord | undefined): void {
    const dir = reach(io, join(io.configDir, t), 'nothing of ours to remove there');
    if (!dir || dir.kind === 'missing') return;
    if (dir.kind !== 'dir') throw new Error(`${dir.path} is not a directory`);

    removeLine(io, dir, record);

    const ours = join(dir.path, OUR_DIR);
    const kind = io.lstat(ours).kind;
    if (kind === 'dir') {
        for (const name of SHIPPED_FILES[t]) {
            const file = join(ours, name);
            if (io.lstat(file).kind !== 'missing') io.deleteFile(file);
        }
        if (io.listDir(ours).length === 0) io.deleteFile(ours);
    } else if (kind !== 'missing') {
        // Only a real directory is ours; nothing is deleted through a link.
        note(io, `${ours} is a ${kind}, not a directory; leaving it${kind === 'symlink' ? ' and its target' : ''} alone`);
    }

    const plain = join(io.configDir, t);
    if (record?.createdDir && io.lstat(plain).kind === 'dir' && io.listDir(plain).length === 0) {
        io.deleteFile(plain);
    }
}

function removeFlatpak(io: Io, record: FlatpakRecord): void {
    const link = join(io.dataDir, ...OVERRIDES_PATH);
    // A dangling link holds none of our entries; the dirs below are still tried.
    const file = reach(io, link, 'no entries of ours to remove there');
    if (file) {
        const text = file.kind === 'missing' ? null : io.readText(file.path);
        // A file (or value) GLib cannot read throws here: it is left alone and the record kept.
        const view = text === null ? null : io.readKeyList(text, GROUP, KEY);
        const result = removeEntries(view, record);
        if (result.edit !== null) {
            const out = io.editKeyList(text, GROUP, KEY, result.edit);
            // As for gtk.css: only a regular file we created is ours to delete.
            if (result.deleteIfEmpty && out.trim() === '' && io.lstat(link).kind === 'file') io.deleteFile(link);
            else if (out !== text) io.writeText(file.path, out);
        }
    }
    const dirs = allDirs(record).sort((a, b) => b.length - a.length);
    for (const d of dirs) {
        if (io.lstat(d).kind === 'dir' && io.listDir(d).length === 0) io.deleteFile(d);
    }
}

/** Removes everything apply did, as far as the state record says. */
export function remove(io: Io): Outcome {
    const errors: string[] = [];
    const rec = openRecord(io, errors);
    const state = rec.prev;
    const next = rec.next;

    if (state.layout) {
        const record = state.layout;
        attempt(io, errors, 'button-layout', () => {
            const restore = layoutOnRemove(record, io.getLayout());
            if (restore !== null) io.setLayout(restore);
            next.layout = null;
        });
    }

    if (state.flatpak) {
        const record = state.flatpak;
        attempt(io, errors, 'flatpak overrides', () => {
            removeFlatpak(io, record);
            next.flatpak = null;
        });
    }

    for (const t of TOOLKITS) {
        attempt(io, errors, `${t}: removing`, () => {
            removeToolkit(io, t, state.toolkits[t]);
            delete next.toolkits[t];
        });
    }

    saveRecord(io, errors, rec, 'writing the state');
    return {errors};
}
