// Scratch environment shared by the window-buttons gjs tests: refuses to
// run unless HOME, every XDG dir and GSettings are in scratch, then loads
// the built modules and sets up fixture "shipped" files. Importing this
// module runs the guard first, before anything is touched.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import System from 'system';

import {put, rmTree} from './window-buttons-harness.js';

// -- Guard: never touch a real home, config or dconf -----------------------

const DIR_VARS = ['HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME', 'XDG_RUNTIME_DIR'];
function refuse(why) {
    printerr(`refusing to run: ${why}`);
    System.exit(2);
}
if (GLib.getenv('GSETTINGS_BACKEND') !== 'memory') refuse('GSETTINGS_BACKEND must be memory');
for (const name of DIR_VARS) {
    const value = GLib.getenv(name);
    if (!value || !value.startsWith('/')) refuse(`${name} must be set to an absolute path`);
    const canonical = GLib.canonicalize_filename(value, null);
    if (canonical === '/home' || canonical.startsWith('/home/')) refuse(`${name}=${value} is under /home`);
}
const bus = GLib.getenv('DBUS_SESSION_BUS_ADDRESS');
if (bus && !bus.startsWith('unix:path=/tmp/')) refuse('a real session bus is in the environment');

export const {createGioIo} = await import('../../build/window-buttons/gio-io.js');
export const {apply} = await import('../../build/window-buttons/apply.js');
export const {remove} = await import('../../build/window-buttons/remove.js');
export const {IMPORT_LINE} = await import('../../build/window-buttons/gtk-css.js');
export const {OUR_LAYOUT, LAYOUT_SCHEMA, LAYOUT_KEY} = await import('../../build/window-buttons/layout.js');
export const {SHIPPED_FILES, TOOLKITS} = await import('../../build/window-buttons/shipped.js');

export const CONFIG = GLib.getenv('XDG_CONFIG_HOME');
export const DATA = GLib.getenv('XDG_DATA_HOME');
export const STATE = GLib.getenv('XDG_STATE_HOME');
export const WORK = `${GLib.getenv('XDG_CACHE_HOME')}/wb-test`;
export const EXT = `${WORK}/ext`;
export const STATE_FILE = `${STATE}/escapefromny/window-buttons.json`;
export const OVERRIDES = `${DATA}/flatpak/overrides/global`;
export const CSS3 = `${CONFIG}/gtk-3.0/gtk.css`;
export const CSS4 = `${CONFIG}/gtk-4.0/gtk.css`;
export const L = IMPORT_LINE;
export const PATH = GLib.getenv('PATH');

export const logs = [];
export function fresh() {
    for (const dir of [CONFIG, DATA, STATE, `${WORK}/dots`]) {
        rmTree(dir);
        GLib.mkdir_with_parents(dir, 0o755);
    }
    logs.length = 0;
    GLib.setenv('PATH', PATH, true);
    wm.reset(LAYOUT_KEY);
    return createGioIo(m => logs.push(m));
}
export function withFlatpak(on) {
    GLib.mkdir_with_parents(`${WORK}/bin`, 0o755);
    if (on) put(`${WORK}/bin/flatpak`, '#!/bin/sh\nexit 0\n', 0o755);
    GLib.setenv('PATH', on ? `${WORK}/bin:${PATH}` : PATH, true);
}

// Fixture "shipped" files, standing in for resources/window-buttons/.
for (const t of TOOLKITS) for (const name of SHIPPED_FILES[t]) put(`${EXT}/window-buttons/${t}/${name}`, `/* ${t} ${name} */\n`);
export const wm = new Gio.Settings({schema_id: LAYOUT_SCHEMA});
export const DEFAULT = wm.get_string(LAYOUT_KEY);

/** Empties the scratch dirs again and deletes the fixture tree. */
export function cleanUp() {
    fresh();
    rmTree(WORK);
}
