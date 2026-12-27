/**
 * Runs the menu bar while `menubar-enabled` is on. If it cannot be kept
 * running the panel stays until the setting is turned off and on again, or
 * the next login.
 */

import type Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {startMenubar} from './host-shell.js';

const KEY = 'menubar-enabled';

let settings: Gio.Settings | null = null;
let watch = 0;
let stop: (() => void) | null = null;
let later = 0;
/** Kept over a lock of the screen, which turns the extension off and on. */
let gaveUp = false;

function halt(): void {
    if (later) GLib.source_remove(later);
    later = 0;
    stop?.();
    stop = null;
}

function follow(): void {
    if (!settings?.get_boolean(KEY)) {
        gaveUp = false;
        halt();
        return;
    }
    if (stop || gaveUp) return;
    try {
        stop = startMenubar(() => {
            gaveUp = true;
            // Not from inside its own call.
            later = GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                later = 0;
                halt();
                return GLib.SOURCE_REMOVE;
            });
        });
    } catch (e) {
        console.log(`[escapefromny] menu bar: cannot start: ${e}`);
    }
}

export function enable(from: Gio.Settings): void {
    disable();
    settings = from;
    watch = settings.connect(`changed::${KEY}`, follow);
    follow();
}

export function disable(): void {
    if (settings && watch) settings.disconnect(watch);
    watch = 0;
    settings = null;
    halt();
}
