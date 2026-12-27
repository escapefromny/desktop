/**
 * Runs `efny-dock` while `dock-enabled` is on and manages Ubuntu Dock /
 * Dash to Dock coexistence (`coexist.ts`). If the dock program cannot be
 * kept running, it stops cleanly until `dock-enabled` is toggled off and
 * on again or the next login.
 */

import type Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {DockCoexistence} from './coexist.js';
import {type ProcessDock, startProcessDock} from './host-shell.js';
import {ENABLED_KEY} from './settings.js';

const logLine = (message: string) => log(message);

let settings: Gio.Settings | null = null;
let watch = 0;
let dock: ProcessDock | null = null;
let later = 0;
let coexistence: DockCoexistence | null = null;
/** Kept over a lock of the screen, which turns the extension off and on. */
let gaveUp = false;

function halt(): void {
    if (later) GLib.source_remove(later);
    later = 0;
    const d = dock;
    dock = null;
    try {
        d?.stop();
    } catch (e) {
        logLine(`[escapefromny] dock: stop failed: ${e}`);
    }
}

function sync(): void {
    let on = false;
    try {
        on = settings?.get_boolean(ENABLED_KEY) ?? false;
    } catch (e) {
        logLine(`[escapefromny] dock: reading ${ENABLED_KEY} failed: ${e}`);
    }
    if (!on) {
        gaveUp = false;
        halt();
        return;
    }
    if (dock || gaveUp || !settings) return;
    try {
        dock = startProcessDock(settings, reason => {
            gaveUp = true;
            logLine(`[escapefromny] dock: the dock program cannot be used (${reason}); `
                + 'stopping until dock-enabled is toggled or the next login');
            // Never tear down synchronously from inside the host's own callback.
            if (!later) {
                later = GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                    later = 0;
                    halt();
                    return GLib.SOURCE_REMOVE;
                });
            }
        }, logLine);
    } catch (e) {
        logLine(`[escapefromny] dock: start failed: ${e}`);
    }
}

/** Follows `dock-enabled` and watches Ubuntu Dock / Dash to Dock coexistence. */
export function enable(from: Gio.Settings, uuid: string): void {
    disable();
    settings = from;
    try {
        watch = settings.connect(`changed::${ENABLED_KEY}`, sync);
    } catch (e) {
        logLine(`[escapefromny] dock: watching ${ENABLED_KEY} failed: ${e}`);
    }
    sync();
    try {
        coexistence = new DockCoexistence(from, uuid, logLine);
    } catch (e) {
        logLine(`[escapefromny] dock: watching other docks failed: ${e}`);
    }
}

/** Tears down the dock host and restores replaced docks on a user disable. Idempotent. */
export function disable(): void {
    if (settings && watch) {
        try {
            settings.disconnect(watch);
        } catch (e) {
            logLine(`[escapefromny] dock: disconnect failed: ${e}`);
        }
    }
    watch = 0;
    settings = null;
    halt();
    const c = coexistence;
    coexistence = null;
    c?.stop();
}
