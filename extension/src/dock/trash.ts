/**
 * The Trash item: its full/empty state, opening it and emptying it.
 *
 * The trash is GVfs's `trash:///` (every trash the user has, on every
 * volume) when GIO has the `trash` scheme. Without GVfs (a minimal session,
 * or the headless smoke with `GIO_USE_VFS=local`) it is the home trash of
 * the XDG trash spec, `$XDG_DATA_HOME/Trash`: `files` holds the items and
 * `info` their records, so emptying clears both and the state follows
 * `files`.
 *
 * A `Gio.FileMonitor` on each state root refreshes the full/empty state;
 * the monitors and any check or delete still running are released in
 * `destroy()`. Emptying asks first (`trash-dialog.ts`) and runs on GIO's
 * asynchronous calls, so it never blocks the shell.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {deleteFile, listDir, openUri} from './gio-async.js';
import {confirmEmptyTrash, type ConfirmDialog} from './trash-dialog.js';
import type {EmptyResult, TrashFs} from './trash-model.js';
import {anyInTrash, emptyTrash, TrashState, trashIconName} from './trash-model.js';
import {TRASH_URI} from './tuning.js';

interface Roots {
    /** What emptying clears. */
    empty: Gio.File[];
    /** What the full/empty state follows. */
    state: Gio.File[];
}

/** The trash's roots (see the file comment). */
function trashRoots(): Roots {
    if (Gio.Vfs.get_default().get_supported_uri_schemes().includes('trash')) {
        const trash = Gio.File.new_for_uri(TRASH_URI);
        return {empty: [trash], state: [trash]};
    }
    const base = Gio.File.new_for_path(GLib.build_filenamev([GLib.get_user_data_dir(), 'Trash']));
    const files = base.get_child('files');
    return {empty: [files, base.get_child('info')], state: [files]};
}

export class DockTrash {
    readonly #log: (message: string) => void;
    readonly #roots: Roots;
    readonly #state: TrashState;
    readonly #cancellable = new Gio.Cancellable();
    readonly #fs: TrashFs<Gio.File>;
    #monitors: [Gio.FileMonitor, number][] = [];
    #dialog: ConfirmDialog | null = null;
    #destroyed = false;

    constructor(onChange: (full: boolean) => void, log: (message: string) => void) {
        this.#log = log;
        this.#roots = trashRoots();
        this.#state = new TrashState(onChange);
        const cancellable = this.#cancellable;
        this.#fs = {
            children: dir => listDir(dir, cancellable),
            remove: file => deleteFile(file, cancellable),
            hasAny: async dir => (await listDir(dir, cancellable, 1)).length > 0,
        };
        for (const root of this.#roots.state) {
            try {
                const monitor = root.monitor_directory(Gio.FileMonitorFlags.NONE, cancellable);
                this.#monitors.push([monitor, monitor.connect('changed', () => this.refresh())]);
            } catch (e) {
                this.#log(`[escapefromny] dock: watching the trash failed: ${e}`);
            }
        }
        this.refresh();
    }

    /** Whether the trash has anything in it (last known). */
    get full(): boolean {
        return this.#state.full;
    }

    get iconName(): string {
        return trashIconName(this.#state.full);
    }

    /** Checks the trash again; the state changes (and `onChange` runs) only if it flipped. */
    refresh(): Promise<void> {
        return this.#state.refresh(() => anyInTrash(this.#fs, this.#roots.state));
    }

    /** Opens the trash in the file manager. */
    open(): void {
        openUri(TRASH_URI, this.#log);
    }

    /** Asks before emptying (as macOS); empties on confirmation. One dialog at a time. */
    confirmEmpty(): void {
        if (this.#destroyed || this.#dialog) return;
        // Null when it did not open (its `closed` has run already): the next Empty Trash asks again.
        this.#dialog = confirmEmptyTrash(() => {
            this.empty().catch(e => this.#log(`[escapefromny] dock: emptying the trash failed: ${e}`));
        }, () => {
            this.#dialog = null;
        });
    }

    /** Deletes everything in the trash. Resolves when done; failures are logged, not thrown. */
    async empty(): Promise<EmptyResult> {
        const result = await emptyTrash(this.#fs, this.#roots.empty);
        if (result.failed > 0 && !this.#destroyed) {
            this.#log(`[escapefromny] dock: emptying the trash failed for ${result.failed} items: ${result.firstError}`);
        }
        await this.refresh();
        return result;
    }

    destroy(): void {
        this.#destroyed = true;
        this.#state.stop();
        this.#cancellable.cancel();
        for (const [monitor, id] of this.#monitors) {
            monitor.disconnect(id);
            monitor.cancel();
        }
        this.#monitors = [];
        this.#dialog?.destroy();
        this.#dialog = null;
    }
}
