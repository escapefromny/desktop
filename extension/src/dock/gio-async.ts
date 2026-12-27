/**
 * Promise wrappers for the asynchronous GIO calls the dock makes: listing
 * and emptying the Trash, deleting and writing files, opening URIs (and
 * asking the file manager to show them, falling back to opening). Written
 * out per call rather than with `Gio._promisify`, which patches GIO's
 * prototypes for every caller in the shell.
 *
 * Two calls here are synchronous, both for Open at Login and both on a few
 * hundred bytes in the user's own config dir or the app's installed
 * desktop file: `readSmallText` (run when an app's menu opens, so the menu
 * can show Open at Login's state as it opens, and when it is toggled) and
 * the `make_directory_with_parents` in `writeText` (the autostart folder,
 * usually there already). They are not used for anything that can be large
 * or slow, such as the Trash.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const PRIORITY = GLib.PRIORITY_DEFAULT;

/** The entries of a directory (name and type only), read in batches. */
export function listDir(dir: Gio.File, cancellable: Gio.Cancellable | null,
    limit = Infinity): Promise<{file: Gio.File; directory: boolean}[]> {
    return new Promise((resolve, reject) => {
        dir.enumerate_children_async('standard::name,standard::type', Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS,
            PRIORITY, cancellable, (_d, res) => {
                let enumerator: Gio.FileEnumerator;
                try {
                    enumerator = dir.enumerate_children_finish(res);
                } catch (e) {
                    reject(e);
                    return;
                }
                const out: {file: Gio.File; directory: boolean}[] = [];
                const done = (error: unknown) => {
                    enumerator.close_async(PRIORITY, null, (_e, r) => {
                        try {
                            enumerator.close_finish(r);
                        } catch {
                            // Closing an enumerator that failed part way: nothing more to do.
                        }
                    });
                    if (error) reject(error);
                    else resolve(out);
                };
                const next = () => {
                    const batch = Math.max(1, Math.min(64, limit - out.length));
                    enumerator.next_files_async(batch, PRIORITY, cancellable, (_e, r) => {
                        let infos: Gio.FileInfo[];
                        try {
                            infos = enumerator.next_files_finish(r);
                        } catch (e) {
                            done(e);
                            return;
                        }
                        for (const info of infos) {
                            out.push({
                                file: enumerator.get_child(info),
                                directory: info.get_file_type() === Gio.FileType.DIRECTORY,
                            });
                        }
                        if (infos.length === 0 || out.length >= limit) done(null);
                        else next();
                    });
                };
                next();
            });
    });
}

export function deleteFile(file: Gio.File, cancellable: Gio.Cancellable | null): Promise<void> {
    return new Promise((resolve, reject) => {
        file.delete_async(PRIORITY, cancellable, (_f, res) => {
            try {
                file.delete_finish(res);
                resolve();
            } catch (e) {
                reject(e);
            }
        });
    });
}

/** Writes `text` to `file`, replacing it, after making its directory (that step synchronously). */
export function writeText(file: Gio.File, text: string): Promise<void> {
    return new Promise((resolve, reject) => {
        try {
            file.get_parent()?.make_directory_with_parents(null);
        } catch (e) {
            if (!(e instanceof GLib.Error && e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.EXISTS))) {
                reject(e);
                return;
            }
        }
        const bytes = new GLib.Bytes(new TextEncoder().encode(text));
        // The two @girs GLib copies disagree on the Bytes type; it is the same class at runtime.
        file.replace_contents_bytes_async(bytes as never, null, false, Gio.FileCreateFlags.REPLACE_DESTINATION, null, (_f, res) => {
            try {
                file.replace_contents_finish(res);
                resolve();
            } catch (e) {
                reject(e);
            }
        });
    });
}

/** A small local text file's contents, or null when it cannot be read. Synchronous: small files only. */
export function readSmallText(path: string): string | null {
    try {
        const [, bytes] = Gio.File.new_for_path(path).load_contents(null);
        return new TextDecoder().decode(bytes);
    } catch {
        return null;
    }
}

/** Opens a URI with its default handler. Never throws: failures go to `log`. */
export function openUri(uri: string, log: (message: string) => void): void {
    try {
        // The two @girs Gio copies disagree on the context type; it is the same class at runtime.
        Gio.AppInfo.launch_default_for_uri_async(uri, global.create_app_launch_context(0, -1) as never, null,
            (_s, res) => {
                try {
                    Gio.AppInfo.launch_default_for_uri_finish(res);
                } catch (e) {
                    log(`[escapefromny] dock: opening ${uri} failed: ${e}`);
                }
            });
    } catch (e) {
        log(`[escapefromny] dock: opening ${uri} failed: ${e}`);
    }
}

/**
 * Asks the file manager (`org.freedesktop.FileManager1` on the session
 * bus) to `ShowItems` (open each item's folder with it selected) or
 * `ShowFolders` (open the folders) for `uri`; if the call fails, opens
 * `fallbackUri` with its default handler instead. Never throws.
 */
export function fileManager(method: 'ShowItems' | 'ShowFolders', uri: string, fallbackUri: string,
    log: (message: string) => void): void {
    const fallback = () => openUri(fallbackUri, log);
    try {
        // The two @girs GLib copies disagree on the Variant type; it is the same class at runtime.
        const args = new GLib.Variant('(ass)', [[uri], '']) as never;
        Gio.DBus.session.call('org.freedesktop.FileManager1', '/org/freedesktop/FileManager1',
            'org.freedesktop.FileManager1', method, args,
            null, Gio.DBusCallFlags.NONE, -1, null, (conn, res) => {
                try {
                    conn!.call_finish(res);
                } catch {
                    fallback();
                }
            });
    } catch {
        fallback();
    }
}
