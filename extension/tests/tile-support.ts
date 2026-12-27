// Shared by the tile tests: MacKeysTile over a real CabbieController and a
// recording bus, with a recording stand-in for the shell side.

import assert from 'node:assert/strict';

import {CabbieController} from '../src/cabbie/controller.js';
import type {FocusTuple} from '../src/cabbie/focus.js';
import {TOGGLE_SHORTCUT_KEY} from '../src/cabbie/shortcut.js';
import {
    MacKeysTile,
    type MacKeysSource,
    type TileHandlers,
    type TileShell,
    type TileWidget,
} from '../src/cabbie/tile-control.js';
import {tileStateOf, type MenuEntry, type TileView} from '../src/cabbie/tile.js';
import {FakeBus, FakeTimer, flush} from './fakes.js';

export const TERM: FocusTuple = ['org.gnome.Ptyxis', 'org.gnome.Ptyxis', 'bash'];
export const OWNER = ':1.42';
export const STATUS = {
    features: {terminal_ergo: true},
    settings: {capslock_mode: 'caps'},
    setting_choices: {capslock_mode: ['caps', 'cmd']},
};

/** Records what the tile does to Quick Settings and the keybindings. */
export class FakeShell implements TileShell {
    handlers: TileHandlers | null = null;
    renders: {view: TileView; entries: MenuEntry[]}[] = [];
    tiles = 0;
    destroyed = 0;
    keybindings = new Map<string, () => void>();
    log: string[] = [];

    addTile(handlers: TileHandlers): TileWidget {
        this.tiles++;
        this.handlers = handlers;
        this.log.push('addTile');
        return {
            render: (view, entries) => {
                this.renders.push({view, entries});
            },
            destroy: () => {
                this.destroyed++;
                this.log.push('destroy');
            },
        };
    }

    addKeybinding(name: string, handler: () => void): void {
        assert.equal(this.keybindings.has(name), false, `${name} bound twice`);
        this.keybindings.set(name, handler);
        this.log.push(`addKeybinding ${name}`);
    }

    removeKeybinding(name: string): void {
        assert.equal(this.keybindings.delete(name), true, `${name} removed but not bound`);
        this.log.push(`removeKeybinding ${name}`);
    }

    get last(): {view: TileView; entries: MenuEntry[]} {
        return this.renders.at(-1)!;
    }

    press(): void {
        this.keybindings.get(TOGGLE_SHORTCUT_KEY)!();
    }
}

/**
 * The pieces index.ts and quick-settings.ts put together: the controller,
 * the `keyboard-enabled` setting (saving it calls setEnabled, as its
 * change handler does) and the tile.
 */
export function setup(preference: boolean) {
    const bus = new FakeBus();
    const shell = new FakeShell();
    const listeners = new Set<() => void>();
    const saved: boolean[] = [];
    let controller: CabbieController | null = null;
    controller = new CabbieController(
        {
            bus,
            timer: new FakeTimer(),
            readWindowFocus: () => TERM,
            onChanged: () => {
                for (const l of [...listeners]) l();
            },
            savePreference: enabled => {
                saved.push(enabled);
                controller?.setEnabled(enabled);
            },
        },
        preference,
    );
    const source: MacKeysSource = {
        tileState: () => (controller === null ? null : tileStateOf(controller)),
        subscribe: listener => {
            listeners.add(listener);
            return () => listeners.delete(listener);
        },
        activateToggle: () => controller?.activateToggle(),
        setFeature: (name, on) => controller?.setFeature(name, on),
        setSetting: (name, value) => controller?.setSetting(name, value),
    };
    const tile = new MacKeysTile(source, shell);
    return {
        bus, shell, listeners, saved, tile,
        get controller() {
            return controller!;
        },
        dropController() {
            controller = null;
        },
    };
}

export type T = ReturnType<typeof setup>;

export async function appear(t: T, daemonEnabled: unknown, raw: object = STATUS) {
    t.controller.daemonAppeared(OWNER);
    t.bus.statusReplies.at(-1)!.resolve({...raw, enabled: daemonEnabled});
    await flush();
}

export async function daemonReports(t: T, daemonEnabled: boolean) {
    t.controller.statusChanged();
    t.bus.statusReplies.at(-1)!.resolve({...STATUS, enabled: daemonEnabled});
    await flush();
}
