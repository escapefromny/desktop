/**
 * Reading a stacked folder with GIO's asynchronous calls (DK-45, P0.2 e):
 * `enumerate_children_async` and `next_files_async` in batches of
 * `STACK_READ_BATCH`, with an explicit attribute list (no wildcards;
 * `standard::content-type`, not the name-only fast one; `time::created`
 * asked for by name), symlinks followed (a link shows its target's type,
 * icon and dates; a broken one its own). Times are microseconds.
 * Thumbnails are only looked up (`thumbnail::path`, used when set and
 * valid), for the items a tile shows: the dock never makes thumbnails.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {STACK_READ_BATCH} from '../tuning.js';
import {type ReadError, thumbnailOf} from './folder-state.js';
import type {StackFileInfo} from './sort.js';

const PRIORITY = GLib.PRIORITY_DEFAULT;

/** One file in a stacked folder: what sorting needs, plus what tiles and views draw and open. */
export interface FolderItem extends StackFileInfo {
    /** The entry's URI in the folder (a symlink's own; opening it opens the target). */
    uri: string;
    contentType: string;
    /** The themed icon for its content type (`standard::icon`). */
    gicon: Gio.Icon | null;
    symlink: boolean;
    /** A symlink's target as stored; null for anything else. */
    target: string | null;
}

/** The folder's own facts: its display name and icon (`folder-download` for the XDG download dir). */
export interface FolderFacts {
    name: string;
    gicon: Gio.Icon | null;
}

export const ITEM_ATTRIBUTES = [
    'standard::name', 'standard::display-name', 'standard::type', 'standard::is-hidden', 'standard::is-backup',
    'standard::is-symlink', 'standard::symlink-target', 'standard::content-type', 'standard::icon',
    'time::modified', 'time::modified-usec', 'time::created', 'time::created-usec',
].join(',');
const FOLDER_ATTRIBUTES = 'standard::display-name,standard::icon';
const THUMBNAIL_ATTRIBUTES = 'thumbnail::path,thumbnail::is-valid,thumbnail::failed';

/** Why a read failed. */
export function readErrorKind(e: unknown): ReadError {
    if (!(e instanceof GLib.Error)) return 'unreadable';
    if (e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED)) return 'cancelled';
    if (e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND)) return 'not-found';
    if (e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_DIRECTORY)) return 'not-folder';
    return 'unreadable';
}

/** A time attribute in microseconds, or null when the file system has none. */
function micros(info: Gio.FileInfo, name: 'modified' | 'created'): number | null {
    if (!info.has_attribute(`time::${name}`)) return null;
    return info.get_attribute_uint64(`time::${name}`) * 1e6 + info.get_attribute_uint32(`time::${name}-usec`);
}

/** The content type's description ("PDF document"), cached per type in `kinds`. */
function kindOf(contentType: string, kinds: Map<string, string>): string {
    let kind = kinds.get(contentType);
    if (kind === undefined) {
        kind = Gio.content_type_get_description(contentType) ?? contentType;
        kinds.set(contentType, kind);
    }
    return kind;
}

function itemOf(child: Gio.File, info: Gio.FileInfo, kinds: Map<string, string>): FolderItem {
    const contentType = info.get_content_type() ?? 'application/octet-stream';
    const symlink = info.get_is_symlink();
    return {
        name: info.get_name() ?? '',
        displayName: info.get_display_name() ?? info.get_name() ?? '',
        modified: micros(info, 'modified') ?? 0,
        created: micros(info, 'created'),
        kind: kindOf(contentType, kinds),
        hidden: info.get_is_hidden(),
        backup: info.get_is_backup(),
        directory: info.get_file_type() === Gio.FileType.DIRECTORY,
        uri: child.get_uri(),
        contentType,
        gicon: info.get_icon(),
        symlink,
        // Asking a non-link for its target logs a GLib-GIO-CRITICAL (P0.2 g).
        target: symlink ? info.get_symlink_target() : null,
    };
}

/** Every entry of `dir` (hidden ones included: sorting leaves them out). Rejects with the GIO error. */
export function readFolder(dir: Gio.File, cancellable: Gio.Cancellable, kinds: Map<string, string>): Promise<FolderItem[]> {
    return new Promise((resolve, reject) => {
        dir.enumerate_children_async(ITEM_ATTRIBUTES, Gio.FileQueryInfoFlags.NONE, PRIORITY, cancellable, (_d, res) => {
            let enumerator: Gio.FileEnumerator;
            try {
                enumerator = dir.enumerate_children_finish(res);
            } catch (e) {
                reject(e);
                return;
            }
            const out: FolderItem[] = [];
            const done = (error: unknown) => {
                enumerator.close_async(PRIORITY, null, (_e, r) => {
                    try {
                        enumerator.close_finish(r);
                    } catch {
                        // Closing after a failure or a cancel: nothing more to do.
                    }
                });
                if (error) reject(error);
                else resolve(out);
            };
            const next = () => enumerator.next_files_async(STACK_READ_BATCH, PRIORITY, cancellable, (_e, r) => {
                let infos: Gio.FileInfo[];
                try {
                    infos = enumerator.next_files_finish(r);
                } catch (e) {
                    done(e);
                    return;
                }
                for (const info of infos) out.push(itemOf(enumerator.get_child(info), info, kinds));
                if (infos.length === 0) done(null);
                else next();
            });
            next();
        });
    });
}

/** The folder's display name and icon. Rejects with the GIO error (a missing folder). */
export function readFolderFacts(dir: Gio.File, cancellable: Gio.Cancellable): Promise<FolderFacts> {
    return new Promise((resolve, reject) => {
        dir.query_info_async(FOLDER_ATTRIBUTES, Gio.FileQueryInfoFlags.NONE, PRIORITY, cancellable, (_d, res) => {
            try {
                const info = dir.query_info_finish(res);
                resolve({name: info.get_display_name() ?? '', gicon: info.get_icon()});
            } catch (e) {
                reject(e);
            }
        });
    });
}

/**
 * The cached thumbnail's path for `uri` when one is set and valid, else
 * null. Rejects only when cancelled; any other failure is "no thumbnail".
 */
export function readThumbnail(uri: string, cancellable: Gio.Cancellable): Promise<string | null> {
    const file = Gio.File.new_for_uri(uri);
    return new Promise((resolve, reject) => {
        file.query_info_async(THUMBNAIL_ATTRIBUTES, Gio.FileQueryInfoFlags.NONE, PRIORITY, cancellable, (_f, res) => {
            try {
                const info = file.query_info_finish(res);
                const flag = (a: string) => (info.has_attribute(a) ? info.get_attribute_boolean(a) : null);
                resolve(thumbnailOf(info.has_attribute('thumbnail::path') ? info.get_attribute_byte_string('thumbnail::path') : null,
                    flag('thumbnail::is-valid'), flag('thumbnail::failed')));
            } catch (e) {
                if (readErrorKind(e) === 'cancelled') reject(e);
                else resolve(null);
            }
        });
    });
}
