/**
 * The program's windows on the shell's screen. Its dock window (`roleOf`)
 * is made a DOCK, kept off the window list and Alt+Tab, put on every
 * workspace, and placed along the bottom of the primary monitor
 * (`windowPlace`) whenever it is shown, changes size or is moved and
 * whenever the monitors change; its other windows are its popups.
 * A strip of the shell's own along that edge (`affectsStruts`) keeps
 * maximized windows off the dock; the program is told the screen and work
 * area, and again whenever they change.
 *
 * Handlers on each window are dropped when it is unmanaged, when a new
 * program run replaces the old (`setRun`), and in `destroy()`, which also
 * takes the strip away.
 */

import Meta from 'gi://Meta';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from '../program/log-once.js';
import type {ProgramProcess} from '../program/process-shell.js';
import type {Rect} from './geometry.js';
import type {Screen} from './protocol-tiles.js';
import {ICON, sameScreen, screenOf, strutRect, windowPlace} from './reach.js';
import {roleOf} from './windows.js';

type Source = {connect(signal: string, callback: (...args: never[]) => unknown): number; disconnect(id: number): void};

export interface PlacementEvents {
    /** The screen or work area changed (not sent twice the same). */
    screen(screen: Screen): void;
    /** One of the program's windows was adopted (the dock) or seen (a popup). */
    window(win: Meta.Window): void;
    /** The dock's window may be somewhere else or another size now, or is gone. */
    placed(): void;
}

const rectOf = (r: {x: number; y: number; width: number; height: number}): Rect =>
    ({x: r.x, y: r.y, width: r.width, height: r.height});

export class DockPlacement {
    readonly #events: PlacementEvents;
    readonly #log: LogOnce;
    readonly #signals: [Source, number][] = [];
    readonly #strut = new St.Widget({name: 'efny-dock-process-strut', reactive: false, opacity: 0});
    #run: ProgramProcess | null = null;
    #dock: {win: Meta.Window; ids: number[]} | null = null;
    readonly #popups = new Map<Meta.Window, number>();
    #told: Screen | null = null;
    #iconSize = ICON;

    constructor(events: PlacementEvents, log: LogOnce, iconSize = ICON) {
        this.#events = events;
        this.#log = log;
        this.#iconSize = iconSize;
        Main.layoutManager.addChrome(this.#strut, {affectsStruts: true});
        const on = (source: Source, signal: string, run: (...args: never[]) => void) =>
            this.#signals.push([source, source.connect(signal, this.#guard(signal, run))]);
        on(global.display as never, 'window-created', (_d: never, win: Meta.Window) => this.#created(win));
        on(Main.layoutManager as never, 'monitors-changed', () => this.#layout());
        on(global.display as never, 'workareas-changed', () => this.#tell());
        this.#layout();
    }

    /** The shell's strip along the dock's edge (the drop target in the overview, `drag-shell.ts`). */
    get strut(): St.Widget {
        return this.#strut;
    }

    get window(): Meta.Window | null {
        return this.#dock?.win ?? null;
    }

    /** A menu or stack view of the program's is open. */
    get popupOpen(): boolean {
        return this.#popups.size > 0;
    }

    owns(win: Meta.Window): boolean {
        return this.#run?.owns(win) ?? false;
    }

    /** The screen as the program should know it now, or null with no primary monitor. */
    screen(): Screen | null {
        const m = Main.layoutManager.primaryMonitor;
        if (!m) return null;
        const work = Main.layoutManager.getWorkAreaForMonitor(Main.layoutManager.primaryIndex);
        return screenOf(rectOf(m), rectOf(work), global.display.get_monitor_scale(m.index));
    }

    /** Updates the resting icon size used to reserve the shell's bottom strut. */
    setIconSize(iconSize: number): void {
        if (iconSize === this.#iconSize) return;
        this.#iconSize = iconSize;
        this.#layout();
    }

    /** A new program run (or none): its windows are the ones to adopt; the last one's are forgotten. */
    setRun(run: ProgramProcess | null): void {
        this.#forgetDock();
        this.#forgetPopups();
        this.#run = run;
        this.#told = null;
    }

    destroy(): void {
        for (const [source, id] of this.#signals) source.disconnect(id);
        this.#signals.length = 0;
        this.setRun(null);
        Main.layoutManager.removeChrome(this.#strut);
        this.#strut.destroy();
    }

    #created(win: Meta.Window): void {
        const role = roleOf(this.owns(win), this.#dock !== null, win.get_transient_for() !== null);
        if (role === 'other') return;
        if (role === 'dock') this.#adopt(win);
        else this.#popups.set(win, win.connect('unmanaged', this.#guard('unmanaged', () => this.#popupGone(win))));
        this.#events.window(win);
    }

    #adopt(win: Meta.Window): void {
        win.set_type(Meta.WindowType.DOCK);
        win.hide_from_window_list();
        win.stick();
        const place = () => this.#place();
        this.#dock = {win, ids: [
            win.connect('shown', this.#guard('shown', place)),
            win.connect('size-changed', this.#guard('size-changed', place)),
            // Moving it where it already is changes nothing and says nothing, so this ends.
            win.connect('position-changed', this.#guard('position-changed', place)),
            win.connect('unmanaged', this.#guard('unmanaged', () => this.#forgetDock())),
        ]};
        this.#place();
    }

    /** A handler for `signal`: what it throws is logged once and goes no further. */
    #guard<A extends unknown[]>(signal: string, run: (...args: A) => void): (...args: A) => void {
        return this.#log.guard(`failed:${signal}`, `following ${signal}`, run);
    }

    #forgetDock(): void {
        const dock = this.#dock;
        this.#dock = null;
        if (!dock) return;
        for (const id of dock.ids) dock.win.disconnect(id);
        this.#events.placed();
    }

    #popupGone(win: Meta.Window): void {
        const id = this.#popups.get(win);
        this.#popups.delete(win);
        if (id !== undefined) win.disconnect(id);
    }

    #forgetPopups(): void {
        for (const [win, id] of this.#popups) win.disconnect(id);
        this.#popups.clear();
    }

    #place(): void {
        const m = Main.layoutManager.primaryMonitor;
        const win = this.#dock?.win;
        if (!m || !win) return;
        const frame = win.get_frame_rect();
        const at = windowPlace(rectOf(m), frame);
        if (frame.x !== at.x || frame.y !== at.y) win.move_frame(false, at.x, at.y);
        this.#events.placed();
    }

    #layout(): void {
        const m = Main.layoutManager.primaryMonitor;
        this.#strut.visible = m !== null;
        if (m) {
            const r = strutRect(rectOf(m), this.#iconSize);
            this.#strut.set_position(r.x, r.y);
            this.#strut.set_size(r.width, r.height);
        }
        this.#place();
        this.#tell();
    }

    #tell(): void {
        const screen = this.screen();
        if (!screen || sameScreen(screen, this.#told)) return;
        this.#told = screen;
        this.#events.screen(screen);
    }
}
