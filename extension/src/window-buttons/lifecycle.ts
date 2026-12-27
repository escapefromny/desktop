/**
 * When the window buttons are applied and removed.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * Apply and remove run only when the setting changes, plus a reconcile
 * when the extension enables. Stopping (extension disable: lock screen,
 * logout) only disconnects; the buttons stay. Nothing here ever throws.
 */

import {apply} from './apply.js';
import {hasState, type Io} from './io.js';
import {remove} from './remove.js';
import {note} from './report.js';
import {ENABLED_KEY} from './shipped.js';

export interface SettingsLike {
    get_boolean(key: string): boolean;
    connect(signal: string, callback: () => void): number;
    disconnect(id: number): void;
}

/**
 * Reconciles once, then follows `window-buttons-enabled`. Returns the
 * function that stops following it. `makeIo` is called once; `log`
 * reports what escapes everything else.
 */
export function start(settings: SettingsLike, makeIo: () => Io, extensionDir: string,
    log: (message: string) => void): () => void {
    let io: Io | null = null;
    const guard = (what: string, body: (io: Io) => void) => {
        try {
            io ??= makeIo();
            body(io);
        } catch (e) {
            log(`[escapefromny] window buttons: ${what} failed: ${e}`);
        }
    };
    const follow = (io: Io) => {
        if (settings.get_boolean(ENABLED_KEY)) apply(io, extensionDir);
        else remove(io);
    };

    guard('reconcile', io => {
        if (settings.get_boolean(ENABLED_KEY)) apply(io, extensionDir);
        else if (hasState(io)) {
            note(io, 'turned off while the extension was disabled; removing');
            remove(io);
        }
    });

    let id: number | null = null;
    try {
        id = settings.connect(`changed::${ENABLED_KEY}`, () => guard('setting change', follow));
    } catch (e) {
        log(`[escapefromny] window buttons: watching the setting failed: ${e}`);
    }

    return () => {
        if (id === null) return;
        try {
            settings.disconnect(id);
        } catch (e) {
            log(`[escapefromny] window buttons: disconnect failed: ${e}`);
        }
        id = null;
    };
}
