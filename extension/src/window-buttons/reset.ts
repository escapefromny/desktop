/**
 * Standalone reset for uninstalling: `gjs -m <extension>/window-buttons/reset.js`.
 *
 * Runs the same remove as turning `window-buttons-enabled` off, driven by
 * the state record, without GNOME Shell, then waits for GSettings writes
 * to reach dconf (which the shell itself never does). It does not change
 * the setting.
 * Exits 0 when everything was removed, 1 when a step failed (rerun it once
 * the cause is fixed), 2 when it could not run at all.
 */

import Gio from 'gi://Gio';
import System from 'system';

import {createGioIo} from './gio-io.js';
import {remove} from './remove.js';

let code: number;
try {
    const outcome = remove(createGioIo(message => printerr(message)));
    // This process exits next: make sure a restored button-layout reaches dconf.
    Gio.Settings.sync();
    code = outcome.errors.length === 0 ? 0 : 1;
} catch (e) {
    printerr(`[escapefromny] window buttons: reset failed: ${e}`);
    code = 2;
}
System.exit(code);
