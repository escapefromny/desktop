/**
 * macOS-style window buttons for GTK apps, switched by
 * `window-buttons-enabled`.
 *
 * `enable()` reconciles with the setting and follows it; `disable()` only
 * stops following it. GNOME Shell disables extensions on the lock screen
 * and at logout, and the buttons must not flicker off then.
 */

import type Gio from 'gi://Gio';

import {createGioIo} from './gio-io.js';
import {start} from './lifecycle.js';

const logLine = (message: string) => log(message);

let stop: (() => void) | null = null;

export function enable(settings: Gio.Settings, extensionDir: string): void {
    if (stop) return;
    stop = start(settings, () => createGioIo(logLine), extensionDir, logLine);
}

export function disable(): void {
    stop?.();
    stop = null;
}
