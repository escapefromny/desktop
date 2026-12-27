/**
 * The bar's window on the shell's screen: made a DOCK, kept off the window
 * list, on every workspace, at the top of the primary monitor. Its other
 * windows are its menus. A strip of the shell's own keeps maximized
 * windows off it.
 */

import Meta from 'gi://Meta';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from '../program/log-once.js';
import type {ProgramProcess} from '../program/process-shell.js';

/** The bar's height (`BAR` in crates/menubar/src/ui/style.rs). */
export const BAR = 32;

type Source = {connect(signal: string, callback: (...args: never[]) => unknown): number; disconnect(id: number): void};

export interface PlacementEvents {
    screen(width: number, height: number): void;
    /** The bar can be seen, or no longer. */
    shown(there: boolean): void;
    /** The bar or a menu of its is there. */
    window(win: Meta.Window): void;
}

export class BarPlacement {
    readonly #events: PlacementEvents;
    readonly #log: LogOnce;
    readonly #signals: [Source, number][] = [];
    readonly #strut = new St.Widget({name: 'efny-menubar-strut', reactive: false, opacity: 0});
    #run: ProgramProcess | null = null;
    #bar: {win: Meta.Window; ids: number[]} | null = null;
    readonly #menus = new Map<Meta.Window, number>();

    constructor(events: PlacementEvents, log: LogOnce) {
        this.#events = events;
        this.#log = log;
        Main.layoutManager.addChrome(this.#strut, {affectsStruts: true});
        const on = (source: unknown, signal: string, run: (...args: never[]) => void) => {
            const s = source as Source;
            this.#signals.push([s, s.connect(signal, this.#guard(signal, run))]);
        };
        on(global.display, 'window-created', (_d: never, win: Meta.Window) => this.#created(win));
        on(Main.layoutManager, 'monitors-changed', () => this.#layout());
        this.#layout();
    }

    get window(): Meta.Window | null {
        return this.#bar?.win ?? null;
    }

    /** Whether the point is on the bar. */
    reaches(x: number, y: number): boolean {
        const r = this.#bar?.win.get_frame_rect();
        return r !== undefined && x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
    }

    get menuOpen(): boolean {
        return this.#menus.size > 0;
    }

    owns(win: Meta.Window): boolean {
        return this.#run?.owns(win) ?? false;
    }

    /** The primary monitor's size, or null without one. */
    screen(): {width: number; height: number} | null {
        const m = Main.layoutManager.primaryMonitor;
        return m && {width: m.width, height: m.height};
    }

    /** A new run of the program, or none: the last one's windows are forgotten. */
    setRun(run: ProgramProcess | null): void {
        this.#forget();
        for (const [win, id] of this.#menus) win.disconnect(id);
        this.#menus.clear();
        this.#run = run;
    }

    destroy(): void {
        for (const [source, id] of this.#signals) source.disconnect(id);
        this.#signals.length = 0;
        this.setRun(null);
        Main.layoutManager.removeChrome(this.#strut);
        this.#strut.destroy();
    }

    #guard<A extends unknown[]>(signal: string, run: (...args: A) => void): (...args: A) => void {
        return this.#log.guard(`failed:${signal}`, `following ${signal}`, run);
    }

    #created(win: Meta.Window): void {
        if (!this.owns(win)) return;
        if (this.#bar || win.get_transient_for()) {
            this.#menus.set(win, win.connect('unmanaged', this.#guard('unmanaged', () => {
                const id = this.#menus.get(win);
                this.#menus.delete(win);
                if (id !== undefined) win.disconnect(id);
            })));
            this.#events.window(win);
            return;
        }
        win.set_type(Meta.WindowType.DOCK);
        win.hide_from_window_list();
        win.stick();
        this.#bar = {win, ids: [
            win.connect('shown', this.#guard('shown', () => {
                this.#place();
                this.#events.shown(true);
            })),
            win.connect('size-changed', this.#guard('size-changed', () => this.#place())),
            win.connect('unmanaged', this.#guard('unmanaged', () => this.#forget())),
        ]};
        this.#place();
        this.#events.window(win);
    }

    #forget(): void {
        const bar = this.#bar;
        this.#bar = null;
        if (!bar) return;
        for (const id of bar.ids) bar.win.disconnect(id);
        this.#events.shown(false);
    }

    #place(): void {
        const m = Main.layoutManager.primaryMonitor;
        const win = this.#bar?.win;
        if (!m || !win) return;
        const frame = win.get_frame_rect();
        if (frame.x !== m.x || frame.y !== m.y) win.move_frame(false, m.x, m.y);
    }

    #layout(): void {
        const m = Main.layoutManager.primaryMonitor;
        this.#strut.visible = m !== null;
        if (!m) return;
        this.#strut.set_position(m.x, m.y);
        this.#strut.set_size(m.width, BAR);
        this.#place();
        this.#events.screen(m.width, m.height);
    }
}
