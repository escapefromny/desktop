/**
 * The Gio/GLib `Io` the extension and the reset use.
 *
 * Synchronous Gio on small files. Paths come from GLib's user dirs, so the
 * XDG variables decide where everything goes. Writes are atomic and
 * durable: `g_file_set_contents_full()` with `CONSISTENT` writes a temp
 * file beside the target, flushes it to disk and renames it over the
 * target, keeping the target's mode. GSettings writes are not flushed here
 * (that would block the shell on dconf); the reset flushes them itself.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {editKeyList, readKeyList} from './gio-keyfile.js';
import type {Io} from './io.js';
import {LAYOUT_KEY, LAYOUT_SCHEMA} from './layout.js';
import type {Lstat} from './paths.js';

const NOFOLLOW = Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS;

function isError(e: unknown, code: number): boolean {
    return e instanceof GLib.Error && e.matches(Gio.IOErrorEnum, code);
}

const file = (path: string) => Gio.File.new_for_path(path);

function decode(bytes: Uint8Array): string {
    // The BOM is kept as U+FEFF so writing the text back keeps it.
    const bom = bytes.length >= 3 && bytes[0] === 0xEF && bytes[1] === 0xBB && bytes[2] === 0xBF;
    const text = new TextDecoder('utf-8', {fatal: true}).decode(bom ? bytes.subarray(3) : bytes);
    return bom ? '﻿' + text : text;
}

function lstat(path: string): Lstat {
    let info: Gio.FileInfo;
    try {
        info = file(path).query_info('standard::type,standard::symlink-target,unix::mode', NOFOLLOW, null);
    } catch (e) {
        if (isError(e, Gio.IOErrorEnum.NOT_FOUND) || isError(e, Gio.IOErrorEnum.NOT_DIRECTORY)) {
            return {kind: 'missing'};
        }
        throw e;
    }
    switch (info.get_file_type()) {
    case Gio.FileType.SYMBOLIC_LINK:
        return {kind: 'symlink', target: info.get_symlink_target() ?? ''};
    case Gio.FileType.DIRECTORY:
        return {kind: 'dir'};
    case Gio.FileType.REGULAR:
        return {kind: 'file', mode: info.get_attribute_uint32('unix::mode') & 0o7777};
    default:
        return {kind: 'other'};
    }
}

function readText(path: string): string | null {
    try {
        const [, bytes] = file(path).load_contents(null);
        return decode(bytes);
    } catch (e) {
        if (isError(e, Gio.IOErrorEnum.NOT_FOUND)) return null;
        throw e;
    }
}

function writeText(path: string, text: string): void {
    const before = lstat(path);
    if (before.kind === 'symlink') throw new Error(`${path} is a symlink; write its target`);
    // An existing file keeps its exact mode (GLib keeps it past the umask);
    // a new one gets 0666 less the umask, as any new file would.
    const mode = before.kind === 'file' ? before.mode! : 0o666;
    GLib.file_set_contents_full(path, new TextEncoder().encode(text), GLib.FileSetContentsFlags.CONSISTENT, mode);
}

function makeDir(path: string): void {
    try {
        file(path).make_directory_with_parents(null);
    } catch (e) {
        if (!isError(e, Gio.IOErrorEnum.EXISTS)) throw e;
    }
}

function listDir(path: string): string[] {
    const names: string[] = [];
    const children = file(path).enumerate_children('standard::name', NOFOLLOW, null);
    try {
        for (let info = children.next_file(null); info; info = children.next_file(null)) {
            names.push(info.get_name());
        }
    } finally {
        children.close(null);
    }
    return names;
}

/** Opens `org.gnome.desktop.wm.preferences`, failing (not aborting) when the schema is absent. */
function wmSettings(): Gio.Settings {
    const source = Gio.SettingsSchemaSource.get_default();
    const schema = source?.lookup(LAYOUT_SCHEMA, true);
    if (!schema) throw new Error(`schema ${LAYOUT_SCHEMA} is not installed`);
    return new Gio.Settings({settings_schema: schema});
}

export function createGioIo(log: (message: string) => void): Io {
    let wm: Gio.Settings | null = null;
    const settings = () => (wm ??= wmSettings());
    return {
        configDir: GLib.get_user_config_dir(),
        dataDir: GLib.get_user_data_dir(),
        stateDir: GLib.get_user_state_dir(),
        lstat,
        readText,
        writeText,
        makeDir,
        deleteFile: path => {
            file(path).delete(null);
        },
        moveFile: (src, dst) => {
            file(src).move(file(dst), Gio.FileCopyFlags.OVERWRITE | Gio.FileCopyFlags.NOFOLLOW_SYMLINKS, null, null);
        },
        listDir,
        copyFile: (src, dst) => {
            file(src).copy(file(dst), Gio.FileCopyFlags.OVERWRITE | Gio.FileCopyFlags.NOFOLLOW_SYMLINKS, null, null);
        },
        getLayout: () => settings().get_string(LAYOUT_KEY),
        setLayout: value => {
            if (!settings().set_string(LAYOUT_KEY, value)) throw new Error(`${LAYOUT_KEY} is not writable`);
        },
        readKeyList,
        editKeyList,
        hasFlatpak: () => GLib.find_program_in_path('flatpak') !== null,
        log,
    };
}
