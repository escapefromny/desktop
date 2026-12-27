/**
 * Escape from New York — the "Mac keys" Quick Settings tile (shell side).
 *
 * A QuickMenuToggle in a SystemIndicator added to the Quick Settings menu,
 * and the toggle keybinding. Only renders and forwards: `tile-control.ts`
 * and `tile.ts` hold the logic.
 */

import type Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {QuickMenuToggle, SystemIndicator} from 'resource:///org/gnome/shell/ui/quickSettings.js';

import * as cabbie from './index.js';
import {MacKeysTile, type TileHandlers, type TileShell, type TileWidget} from './tile-control.js';
import {TILE_TITLE, type MenuEntry, type TileView} from './tile.js';

const ICON = 'input-keyboard-symbolic';

function addTile(handlers: TileHandlers): TileWidget {
    const indicator = new SystemIndicator();
    const toggle = new QuickMenuToggle({title: TILE_TITLE, iconName: ICON, toggleMode: false});
    toggle.connect('clicked', () => handlers.click());
    indicator.quickSettingsItems.push(toggle);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    Main.panel.statusArea.quickSettings.addExternalIndicator(indicator as any);

    return {
        render(view: TileView, entries: MenuEntry[]) {
            toggle.set({
                title: view.title,
                subtitle: view.subtitle,
                checked: view.checked,
                menuEnabled: view.menuEnabled,
            });
            const menu = toggle.menu as PopupMenu.PopupMenuBase & {
                setHeader(icon: string, title: string, subtitle?: string): void;
            };
            menu.setHeader(ICON, view.title, view.subtitle ?? '');
            menu.removeAll();
            for (const entry of entries) menu.addMenuItem(menuItem(entry, handlers));
            if (!view.menuEnabled && menu.isOpen) menu.close();
        },
        destroy() {
            toggle.destroy();
            indicator.destroy();
        },
    };
}

function menuItem(entry: MenuEntry, handlers: TileHandlers): PopupMenu.PopupBaseMenuItem {
    if (entry.kind === 'section') return new PopupMenu.PopupSeparatorMenuItem(entry.label);
    const item = new PopupMenu.PopupMenuItem(entry.label);
    if (entry.kind === 'check') {
        item.setOrnament(entry.checked ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE);
    } else {
        item.setOrnament(entry.selected ? PopupMenu.Ornament.DOT : PopupMenu.Ornament.NO_DOT);
    }
    const action = entry.action;
    if (action !== null) item.connect('activate', () => handlers.choose(action));
    return item;
}

function tileShell(settings: Gio.Settings): TileShell {
    return {
        addTile,
        addKeybinding(name, handler) {
            Main.wm.addKeybinding(
                name,
                settings,
                Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
                Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW,
                () => handler(),
            );
        },
        removeKeybinding(name) {
            Main.wm.removeKeybinding(name);
        },
    };
}

let tile: MacKeysTile | null = null;

/** Adds the tile and the toggle keybinding; call after `cabbie.enable`. */
export function enable(settings: Gio.Settings): void {
    if (tile !== null) return;
    tile = new MacKeysTile(
        {
            tileState: cabbie.tileState,
            subscribe: cabbie.subscribe,
            activateToggle: cabbie.activateToggle,
            setFeature: cabbie.setFeature,
            setSetting: cabbie.setSetting,
        },
        tileShell(settings),
    );
    tile.start();
}

/** Removes the tile and the keybinding; call before `cabbie.disable`. */
export function disable(): void {
    tile?.stop();
    tile = null;
}
