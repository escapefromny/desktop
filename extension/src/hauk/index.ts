/**
 * Loads hauk (crates/hauk) into GNOME Shell while `menubar-enabled` is on:
 * with it, apps on Wayland say where their windows' menus are. It is not
 * loaded without the menu bar, as some apps then no longer draw the menus
 * in their windows.
 */

import Gio from 'gi://Gio';

import {Once} from './once.js';

/** Where the installer puts it, alone: GIO loads every module there. */
const DIR = '/usr/local/lib/escapefromny/shell';
const KEY = 'menubar-enabled';

const once = new Once(() => {
    try {
        Gio.io_modules_scan_all_in_directory(DIR);
    } catch (e) {
        console.log(`[escapefromny] hauk: cannot load: ${e}`);
    }
});

let settings: Gio.Settings | null = null;
let watch = 0;

export function enable(from: Gio.Settings): void {
    disable();
    settings = from;
    const follow = () => once.follow(from.get_boolean(KEY));
    watch = settings.connect(`changed::${KEY}`, follow);
    follow();
}

export function disable(): void {
    if (settings && watch) settings.disconnect(watch);
    watch = 0;
    settings = null;
}
