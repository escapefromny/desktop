/**
 * Escape from New York — thin GNOME Shell extension orchestrator.
 * Wires the shell hosts (`efny-dock`, `efny-menubar`), the headless snake
 * focus/actions bridge, cabbie, window buttons, and launch keys.
 */

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import Gio from 'gi://Gio';

import * as cabbie from './cabbie/index.js';
import * as macKeysTile from './cabbie/quick-settings.js';
import * as dock from './dock/index.js';
import * as hauk from './hauk/index.js';
import * as launchKeys from './launch-keys/index.js';
import * as menubar from './menubar/index.js';
import * as snakeBridge from './snake-bridge/index.js';
import * as windowButtons from './window-buttons/index.js';

export default class EscapeFromNY extends Extension {
    #settings: Gio.Settings | null = null;

    enable() {
        log('[escapefromny] Enabled');

        const settings = this.getSettings();
        this.#settings = settings;

        // cabbie stays up whatever its toggle says: with "Mac keys" off it
        // still re-applies SetEnabled(false) when the daemon restarts.
        cabbie.enable(settings);
        macKeysTile.enable(settings);

        // Applies or removes only when the setting changes (and reconciles
        // here); disable() leaves the buttons in place for the lock screen.
        windowButtons.enable(settings, this.path);

        // Mission Control and Launchpad keybindings, following `keys-enabled`.
        launchKeys.enable(settings);

        // Runs `efny-dock` while `dock-enabled` is on and keeps Ubuntu Dock /
        // Dash to Dock off meanwhile.
        dock.enable(settings, this.uuid);

        // Headless focus tracking and window actions bridge for snake; stays
        // enabled ahead of `menubar`, which calls `snakeBridge.refocus()`.
        snakeBridge.enable(settings);

        // Has apps on Wayland say where their menus are, for the menu bar.
        hauk.enable(settings);

        // Runs `efny-menubar` in the panel's place while `menubar-enabled` is on.
        menubar.enable(settings);
    }

    disable() {
        menubar.disable();
        hauk.disable();
        snakeBridge.disable();
        dock.disable();
        launchKeys.disable();
        windowButtons.disable();
        macKeysTile.disable();
        cabbie.disable();

        this.#settings = null;

        log('[escapefromny] Disabled');
    }
}
