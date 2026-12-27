/**
 * Command keybindings (shell side): registers Quit, Hide and Hide Others
 * with the window manager while the snake bridge is enabled.
 */

import type Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {CommandKeys, runOnFocused} from './command-keys.js';
import {focusedWindow, shellWinEnv} from './window-actions.js';

let keys: CommandKeys | null = null;

/** Adds the keybindings, read from `settings` (the extension's own). */
export function enable(settings: Gio.Settings): void {
    if (keys !== null) return;
    keys = new CommandKeys(
        {
            addKeybinding(name, handler) {
                // A held key runs the command once, not once per repeat.
                Main.wm.addKeybinding(
                    name,
                    settings,
                    Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
                    Shell.ActionMode.NORMAL,
                    () => handler(),
                );
            },
            removeKeybinding(name) {
                Main.wm.removeKeybinding(name);
            },
        },
        act => runOnFocused(act, focusedWindow(), shellWinEnv),
        message => log(`[escapefromny] ${message}`),
    );
    keys.start();
}

/** Removes the keybindings. */
export function disable(): void {
    keys?.stop();
    keys = null;
}
