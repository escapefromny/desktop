/**
 * Reading and editing one list key of a key file with GLib's own key-file
 * code, the code Flatpak reads its overrides with.
 *
 * Text in, text out: the caller reads and writes the file (with the usual
 * symlink, mode and atomic-write handling). Comments and translations are
 * kept; GLib normalizes the rest (line endings, spacing around `=`, the
 * escaping of list items, duplicate groups merged).
 */

import GLib from 'gi://GLib';

import type {KeyListEdit, KeyListView} from './io.js';
import {onlyHeaderGone} from './keyfile-group.js';

const FLAGS = GLib.KeyFileFlags.KEEP_COMMENTS | GLib.KeyFileFlags.KEEP_TRANSLATIONS;

/** Parses `text` (`null`: an empty key file); throws when it is not a key file. */
function load(text: string | null): GLib.KeyFile {
    const keyFile = new GLib.KeyFile();
    if (text !== null) keyFile.load_from_bytes(new GLib.Bytes(new TextEncoder().encode(text)), FLAGS);
    return keyFile;
}

function keysOf(keyFile: GLib.KeyFile, group: string): string[] {
    return keyFile.has_group(group) ? keyFile.get_keys(group)[0] : [];
}

const toData = (keyFile: GLib.KeyFile): string => keyFile.to_data()[0];

export function readKeyList(text: string, group: string, key: string): KeyListView {
    const keyFile = load(text);
    if (!keyFile.has_group(group)) return {hasGroup: false, list: null};
    if (!keysOf(keyFile, group).includes(key)) return {hasGroup: true, list: null};
    // Throws for a value GLib cannot read (a lone trailing `\`, an unknown escape).
    return {hasGroup: true, list: keyFile.get_string_list(group, key)};
}

/**
 * Sets or removes `key` in `group`. With `dropEmptyGroup`, the group goes
 * too when that leaves it with no key and no comment, wherever it sits.
 */
export function editKeyList(text: string | null, group: string, key: string, edit: KeyListEdit): string {
    const keyFile = load(text);
    if (edit.list !== null) keyFile.set_string_list(group, key, edit.list);
    else if (keysOf(keyFile, group).includes(key)) keyFile.remove_key(group, key);
    const out = toData(keyFile);
    if (!edit.dropEmptyGroup || !keyFile.has_group(group) || keysOf(keyFile, group).length > 0) return out;
    const without = load(out);
    without.remove_group(group);
    const rest = toData(without);
    return onlyHeaderGone(out, rest, group) ? rest : out;
}
