/**
 * The wallpaper behind the bar, blurred: a strip of it of our own, over the
 * real one and under every window. The bar's window is see-through, and
 * cannot blur what is behind it itself. The bar is told what colour the
 * strip is on the whole, to go by.
 *
 * The strip is drawn by the shell's own code for backgrounds, so it is right
 * for whatever picture, slideshow, zoom and monitor there is.
 */

import Clutter from 'gi://Clutter';
import type GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Background from 'resource:///org/gnome/shell/ui/background.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from '../program/log-once.js';
import type {Timers} from '../program/types.js';
import {average, same, type Color} from './backdrop.js';
import {BAR} from './window-shell.js';

const RADIUS = 40;
/** Once the shell has come to rest after a change. */
const SETTLE_MS = 100;
/** Until it is tried again, if it could not be seen. */
const AGAIN_MS = 1000;
/** A slideshow goes from one picture to the next without saying so. */
const SLIDESHOW_MS = 60_000;

interface Manager {
    backgroundActor: {content: {background: {_animation?: unknown}}} | null;
    connect(signal: string, callback: () => void): number;
    destroy(): void;
}

/** What reads a texture. Called on this, as the shell may have put a wrapper around it that needs it. */
interface Reader {
    composite_to_stream(texture: unknown, x: number, y: number, width: number, height: number, scale: number,
        cursor: null, cursorX: number, cursorY: number, cursorScale: number, stream: Gio.OutputStream,
        done: (source: unknown, result: never) => void): void;
}

export class Backdrop {
    readonly #tell: (color: Color) => void;
    readonly #timers: Timers;
    readonly #log: LogOnce;
    readonly #strip = new St.Widget({name: 'efny-menubar-backdrop', reactive: false, clip_to_allocation: true, visible: false});
    /** The wallpaper in it before it is blurred, drawn by way of a texture that can be looked at. */
    readonly #plain = new St.Widget({reactive: false, clip_to_allocation: true});
    /** Changes nothing: it is there for its texture. */
    readonly #drawn = new Clutter.DesaturateEffect({factor: 0});
    readonly #monitors: number;
    #manager: Manager | null = null;
    #cancel: (() => void) | null = null;
    #color: Color | null = null;
    #gone = false;

    /** `tell` hears the colour each time it is another. */
    constructor(tell: (color: Color) => void, timers: Timers, log: LogOnce) {
        this.#tell = tell;
        this.#timers = timers;
        this.#log = log;
        this.#strip.add_effect(new Shell.BlurEffect({mode: Shell.BlurMode.ACTOR, radius: RADIUS, brightness: 1}));
        this.#plain.add_effect(this.#drawn);
        this.#strip.add_child(this.#plain);
        const group = (Main.layoutManager as unknown as {_backgroundGroup: Clutter.Actor})._backgroundGroup;
        group.add_child(this.#strip);
        this.#monitors = Main.layoutManager.connect('monitors-changed', log.guard('failed:backdrop', 'laying out the backdrop', () => this.#layout()));
        this.#layout();
    }

    /** Null until it is known. */
    get color(): Color | null {
        return this.#color;
    }

    /** The bar is there, or not. */
    show(there: boolean): void {
        this.#strip.visible = there;
        if (there) this.#lookIn(SETTLE_MS);
    }

    destroy(): void {
        this.#gone = true;
        this.#cancel?.();
        Main.layoutManager.disconnect(this.#monitors);
        this.#manager?.destroy();
        this.#manager = null;
        this.#strip.destroy();
    }

    #layout(): void {
        this.#manager?.destroy();
        this.#manager = null;
        const m = Main.layoutManager.primaryMonitor;
        if (!m) return;
        this.#strip.set_position(m.x, m.y);
        this.#strip.set_size(m.width, BAR);
        this.#plain.set_size(m.width, BAR);
        const manager = new (Background as unknown as {BackgroundManager: new (params: object) => Manager}).BackgroundManager({
            container: this.#plain, monitorIndex: m.index, controlPosition: false,
        });
        this.#manager = manager;
        for (const signal of ['loaded', 'changed']) manager.connect(signal, () => this.#lookIn(SETTLE_MS));
    }

    #lookIn(ms: number): void {
        if (this.#gone) return;
        this.#cancel?.();
        this.#cancel = this.#timers.later(ms, this.#log.guard('failed:look', 'looking at the wallpaper', () => {
            this.#cancel = null;
            this.#look();
            if (!this.#cancel && this.#manager?.backgroundActor?.content.background._animation) this.#lookIn(SLIDESHOW_MS);
        }));
    }

    #look(): void {
        // Without the bar there is nobody to tell.
        if (!this.#strip.visible) return;
        const texture = this.#drawn.get_texture();
        // Not drawn yet, or under a fullscreen window.
        if (!texture) return this.#lookIn(AGAIN_MS);
        const stream = Gio.MemoryOutputStream.new_resizable();
        (Shell.Screenshot as unknown as Reader).composite_to_stream(texture, 0, 0, -1, -1, 1, null, 0, 0, 1, stream, this.#log.guard('failed:looked', 'looking at the wallpaper', (_: unknown, result: never) => {
            const picture = Shell.Screenshot.composite_to_stream_finish(result) as GdkPixbuf.Pixbuf | null;
            if (!picture || this.#gone) return;
            const color = average({
                bytes: picture.get_pixels() as unknown as Uint8Array, width: picture.get_width(), height: picture.get_height(),
                channels: picture.get_n_channels(), rowstride: picture.get_rowstride(),
            });
            if (!color || same(color, this.#color)) return;
            this.#color = color;
            this.#tell(color);
        }));
    }
}
