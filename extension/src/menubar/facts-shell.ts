/**
 * Follows the window that has the focus, for the bar's window items: its
 * state, which workspaces and monitors there are. While one of the bar's
 * own menus has the focus it stays with the window from before.
 */

import type Meta from 'gi://Meta';

import type {LogOnce} from '../program/log-once.js';
import {readWindowFacts, type Win, type WindowFacts} from '../snake-bridge/window-acts.js';

type Source = {connect(signal: string, callback: () => void): number; disconnect(id: number): void};

const WINDOW_SIGNALS = [
    'size-changed', 'workspace-changed', 'notify::above', 'notify::on-all-workspaces', 'notify::fullscreen',
    'notify::maximized-horizontally', 'notify::maximized-vertically',
];

export class FocusedFacts {
    readonly #tell: (id: number, facts: WindowFacts | null) => void;
    readonly #ours: (win: Meta.Window) => boolean;
    readonly #log: LogOnce;
    readonly #signals: [Source, number][] = [];
    #win: Meta.Window | null = null;
    #ids: number[] = [];
    #told = '';

    /** `tell` hears of every change, and of nothing twice. `ours` are the bar's windows. */
    constructor(tell: (id: number, facts: WindowFacts | null) => void, ours: (win: Meta.Window) => boolean, log: LogOnce) {
        this.#tell = tell;
        this.#ours = ours;
        this.#log = log;
        const on = (source: unknown, signal: string, run: () => void) => {
            const s = source as Source;
            this.#signals.push([s, s.connect(signal, log.guard(`facts:${signal}`, `following ${signal}`, run))]);
        };
        on(global.display, 'notify::focus-window', () => this.#focus());
        on(global.workspace_manager, 'notify::n-workspaces', () => this.say());
        on(global.backend.get_monitor_manager(), 'monitors-changed', () => this.say());
        this.#focus();
    }

    /** Says how things are again, to a program that knows nothing yet. */
    again(): void {
        this.#told = '';
        this.say();
    }

    say(): void {
        const win = this.#win as unknown as Win | null;
        const facts = win && readWindowFacts(win, global.workspace_manager.get_n_workspaces(), global.display.get_n_monitors());
        const id = win?.get_id() ?? 0;
        const now = JSON.stringify([id, facts]);
        if (now === this.#told) return;
        this.#told = now;
        this.#tell(id, facts);
    }

    destroy(): void {
        for (const [source, id] of this.#signals) source.disconnect(id);
        this.#signals.length = 0;
        this.#leave();
    }

    #leave(): void {
        for (const id of this.#ids) this.#win?.disconnect(id);
        this.#ids = [];
        this.#win = null;
    }

    #focus(): void {
        const win = global.display.focus_window;
        if (win === this.#win || (win && this.#ours(win))) return;
        this.#leave();
        this.#win = win;
        if (win) {
            const on = (signal: string, run: () => void) =>
                this.#ids.push(win.connect(signal as 'unmanaged', this.#log.guard(`facts:${signal}`, `following ${signal}`, run)));
            for (const signal of WINDOW_SIGNALS) on(signal, () => this.say());
            on('unmanaged', () => {
                this.#leave();
                this.say();
            });
        }
        this.say();
    }
}
