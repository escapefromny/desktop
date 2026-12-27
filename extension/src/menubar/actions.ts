/**
 * Does what the bar asks, to the window whose menus it showed and no
 * other, once its menu is gone: the menu holds the keyboard until then,
 * and the window is not the focused one. Pure.
 */

import type {Timers} from '../program/types.js';
import {performWindowAct, type App, type Win, type WinEnv} from '../snake-bridge/window-acts.js';
import type {FromBar} from './protocol.js';

/** What is done to a window. */
type ForWindow = Extract<FromBar, {window: number}>;

/** How often to look whether the menu is gone, and for how long. */
export const LOOK_MS = 20;
export const PATIENCE_MS = 1000;

export interface ActionPorts {
    readonly timers: Timers;
    /** One of the bar's menus is open. */
    menuOpen(): boolean;
    /** The window with this id, or null if it is gone. */
    window(id: number): Win | null;
    /** The windows of the same app as `win`, it included. */
    siblings(win: Win): Win[];
    focused(): number;
    env: Omit<WinEnv, 'appWindows'> & {appOf(win: Win): App | null};
    press(keys: string): void;
    log(kind: string, text: string): void;
}

export class BarActions {
    #cancel = new Set<() => void>();

    constructor(readonly ports: ActionPorts) {}

    run(m: ForWindow): void {
        this.#afterMenu(this.ports.timers.now(), () => (m.type === 'act' ? this.#act(m) : this.#press(m)));
    }

    /** Drops what is still waiting. */
    stop(): void {
        for (const cancel of this.#cancel) cancel();
        this.#cancel.clear();
    }

    #afterMenu(since: number, run: () => void): void {
        const {timers} = this.ports;
        if (!this.ports.menuOpen()) {
            run();
            return;
        }
        if (timers.now() - since >= PATIENCE_MS) {
            this.ports.log('menu-stays', 'the menu did not close, so what was chosen in it is not done');
            return;
        }
        const cancel = timers.later(LOOK_MS, () => {
            this.#cancel.delete(cancel);
            this.#afterMenu(since, run);
        });
        this.#cancel.add(cancel);
    }

    #act(m: ForWindow & {type: 'act'}): void {
        const win = this.ports.window(m.window);
        if (win) performWindowAct(m.act, win, {...this.ports.env, appWindows: () => this.ports.siblings(win)});
        else this.ports.log('window-gone', `the window for ${m.act.kind} is gone`);
    }

    #press(m: ForWindow & {type: 'keys'}): void {
        // A key goes to whatever has the focus, so that must be the window.
        if (this.ports.focused() === m.window) this.ports.press(m.keys);
        else this.ports.log('focus-moved', 'the focus moved, so a key was not sent');
    }
}
