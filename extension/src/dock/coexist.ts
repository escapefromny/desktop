/**
 * Turns Ubuntu Dock and Dash to Dock off while our dock is on and back on
 * after (DK-8), through `Main.extensionManager`'s public
 * `enableExtension`/`disableExtension`/`lookup` and its
 * `extension-state-changed` signal. The decisions are in coexist-model.ts.
 *
 * Changes are applied from an idle, never from inside `enable()`,
 * `disable()` or a signal handler: disabling an extension makes the shell
 * disable and re-enable every extension enabled after it, ours included,
 * which must not happen in the middle of our own enable; and the shell's
 * `disableExtension` reads `disabled-extensions` before it writes it, so an
 * `enableExtension` made from inside our `disable()` would be overwritten.
 * So the restore after the user disables the extension also runs from a
 * one-shot idle, after the shell has finished; it is the one source left
 * after `disable()`, it removes itself, and enabling again cancels it (the
 * new instance reconciles instead).
 */

import GLib from 'gi://GLib';
import type Gio from 'gi://Gio';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {
    isNoop, isUserSession, OTHER_DOCKS, type OtherDock, type Plan, reconcile, sameList, stopKind, userTurnedOn,
} from './coexist-model.js';
import {ENABLED_KEY, REPLACED_DOCKS_KEY} from './settings.js';

interface ExtensionLike {
    enabled?: boolean;
    canChange?: boolean;
    state?: number;
}

function lookup(uuid: string): ExtensionLike | null {
    return (Main.extensionManager.lookup(uuid) as unknown as ExtensionLike | undefined) ?? null;
}

/** The pending restore after a user disable (see above), or 0. */
let pendingRestore = 0;

function readDock(uuid: string): OtherDock {
    const ext = lookup(uuid);
    return {uuid, installed: ext !== null, enabled: ext?.enabled === true, canChange: ext?.canChange !== false};
}

export class DockCoexistence {
    readonly #settings: Gio.Settings;
    readonly #ourUuid: string;
    readonly #log: (message: string) => void;
    #stateId: number | null = null;
    #settingsId: number | null = null;
    #idleId = 0;
    #stopped = false;
    /** Each other dock's `enabled` as last seen, to spot a user turning one on. */
    #seen = new Map<string, boolean>();
    #userTurnedOn = false;

    constructor(settings: Gio.Settings, ourUuid: string, log: (message: string) => void) {
        this.#settings = settings;
        this.#ourUuid = ourUuid;
        this.#log = log;
        if (pendingRestore) GLib.source_remove(pendingRestore);
        pendingRestore = 0;
        for (const uuid of OTHER_DOCKS) {
            const d = readDock(uuid);
            if (d.installed) this.#seen.set(uuid, d.enabled);
        }
        this.#stateId = Main.extensionManager.connect('extension-state-changed',
            (_m: unknown, ext: {uuid?: string}) => {
                this.#stateChanged(ext?.uuid);
                return undefined;
            });
        this.#settingsId = settings.connect(`changed::${ENABLED_KEY}`, () => this.#schedule());
        this.#schedule();
    }

    #oursOn(): boolean {
        return this.#settings.get_boolean(ENABLED_KEY);
    }

    #stateChanged(uuid: string | undefined): void {
        if (!uuid || !OTHER_DOCKS.includes(uuid)) return;
        const now = readDock(uuid);
        const before = this.#seen.get(uuid);
        if (now.installed) this.#seen.set(uuid, now.enabled);
        else this.#seen.delete(uuid);
        if (userTurnedOn(this.#oursOn(), before, now.enabled)) this.#userTurnedOn = true;
        this.#schedule();
    }

    #schedule(): void {
        if (this.#stopped || this.#idleId) return;
        this.#idleId = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            this.#idleId = 0;
            this.#run();
            return GLib.SOURCE_REMOVE;
        });
    }

    #run(): void {
        if (this.#stopped) return;
        try {
            if (this.#userTurnedOn) {
                this.#userTurnedOn = false;
                if (this.#oursOn()) {
                    this.#log('[escapefromny] dock: another dock was turned on; switching the dock off');
                    // The `changed::` handler schedules the restore of the rest.
                    this.#settings.set_boolean(ENABLED_KEY, false);
                    return;
                }
            }
            this.#apply(this.#oursOn());
        } catch (e) {
            this.#log(`[escapefromny] dock: reconciling other docks failed: ${e}`);
        }
    }

    /** Applies the plan for our dock on or off. Stops early if we get disabled meanwhile. */
    #apply(oursOn: boolean): void {
        const record = this.#settings.get_strv(REPLACED_DOCKS_KEY);
        const plan: Plan = reconcile(oursOn, OTHER_DOCKS.map(readDock), record);
        if (isNoop(plan, record)) return;
        // Record first: if disabling another dock re-enables ours (the shell
        // re-orders extensions), the new instance finds the record complete.
        this.#writeRecord(plan.record, record);
        for (const uuid of plan.disable) {
            if (this.#stopped) return;
            this.#log(`[escapefromny] dock: turning off ${uuid}`);
            Main.extensionManager.disableExtension(uuid);
        }
        for (const uuid of plan.enable) {
            this.#log(`[escapefromny] dock: turning ${uuid} back on`);
            Main.extensionManager.enableExtension(uuid);
        }
    }

    #writeRecord(next: string[], current: string[]): void {
        if (sameList(next, current)) return;
        this.#settings.set_strv(REPLACED_DOCKS_KEY, next);
    }

    /**
     * Stops following. When the user disabled the extension, turns the
     * recorded docks back on; on the lock screen or around the shell's
     * re-ordering, leaves them as they are for the next start.
     */
    stop(): void {
        if (this.#stopped) return;
        this.#stopped = true;
        if (this.#idleId) GLib.source_remove(this.#idleId);
        this.#idleId = 0;
        if (this.#stateId !== null) Main.extensionManager.disconnect(this.#stateId);
        this.#stateId = null;
        if (this.#settingsId !== null) this.#settings.disconnect(this.#settingsId);
        this.#settingsId = null;
        const session = Main.sessionMode as {currentMode?: unknown, parentMode?: unknown};
        const kind = stopKind(lookup(this.#ourUuid)?.state, isUserSession(session.currentMode, session.parentMode));
        if (kind !== 'user') return;
        if (pendingRestore) GLib.source_remove(pendingRestore);
        pendingRestore = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            pendingRestore = 0;
            // Our dock counts as off: that plan only enables, so `#stopped`
            // does not cut it short.
            try {
                this.#apply(false);
            } catch (e) {
                this.#log(`[escapefromny] dock: restoring other docks failed: ${e}`);
            }
            return GLib.SOURCE_REMOVE;
        });
    }
}
