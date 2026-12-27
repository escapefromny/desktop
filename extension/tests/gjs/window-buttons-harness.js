// Checks and scratch-file helpers for window-buttons-io.js. Loading this
// module touches nothing; every helper acts only on the paths it is given.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

let failures = 0;
let checks = 0;
export function check(cond, what) {
    checks++;
    if (cond) print(`ok ${checks} - ${what}`);
    else {
        failures++;
        print(`not ok ${checks} - ${what}`);
    }
}
export function throws(fn) {
    try {
        fn();
        return false;
    } catch {
        return true;
    }
}

export const f = p => Gio.File.new_for_path(p);
export const enc = s => new TextEncoder().encode(s);
export function put(path, content, mode) {
    GLib.mkdir_with_parents(GLib.path_get_dirname(path), 0o755);
    GLib.file_set_contents(path, typeof content === 'string' ? enc(content) : content);
    if (mode !== undefined) GLib.chmod(path, mode);
}
export function bytes(path) {
    try {
        return f(path).load_contents(null)[1];
    } catch {
        return null;
    }
}
export const text = path => {
    const b = bytes(path);
    return b === null ? null : new TextDecoder().decode(b);
};
export const exists = path => GLib.file_test(path, GLib.FileTest.EXISTS) || GLib.file_test(path, GLib.FileTest.IS_SYMLINK);
export const isLink = path => GLib.file_test(path, GLib.FileTest.IS_SYMLINK);
export const modeOf = path => f(path).query_info('unix::mode', Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null)
    .get_attribute_uint32('unix::mode') & 0o7777;
export function link(path, target) {
    GLib.mkdir_with_parents(GLib.path_get_dirname(path), 0o755);
    f(path).make_symbolic_link(target, null);
}
export function list(dir) {
    const out = [];
    const e = f(dir).enumerate_children('standard::name', Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null);
    for (let i = e.next_file(null); i; i = e.next_file(null)) out.push(i.get_name());
    e.close(null);
    return out.sort();
}
/** Deletes a tree without following links; the test only calls it on its guarded scratch dirs. */
export function rmTree(path) {
    const info = (() => {
        try {
            return f(path).query_info('standard::type', Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null);
        } catch {
            return null;
        }
    })();
    if (!info) return;
    if (info.get_file_type() === Gio.FileType.DIRECTORY) for (const name of list(path)) rmTree(`${path}/${name}`);
    f(path).delete(null);
}

/** Prints the plan line; returns the number of failed checks. */
export function finish() {
    print(`1..${checks}`);
    if (failures > 0) printerr(`${failures} of ${checks} checks failed`);
    return failures;
}
