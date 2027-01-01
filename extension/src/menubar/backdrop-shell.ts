/**
 * The wallpaper behind the bar, blurred (`program/wallpaper-shell.ts`). The
 * bar is told what colour it is on the whole, to go by.
 */

import Clutter from 'gi://Clutter';
import type GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from '../program/log-once.js';
import type {Timers} from '../program/types.js';
import {BlurredWallpaper} from '../program/wallpaper-shell.js';
import {average, same, type Color} from './backdrop.js';
import {BAR} from './window-shell.js';

/** Once the shell has come to rest after a change. */
const SETTLE_MS = 100;
/** Until it is tried again, if it could not be seen. */
const AGAIN_MS = 1000;
/** A slideshow goes from one picture to the next without saying so. */
const SLIDESHOW_MS = 60_000;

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
    readonly #wallpaper: BlurredWallpaper;
    /** Changes nothing: it is there for its texture, of the wallpaper before it is blurred. */
    readonly #drawn = new Clutter.DesaturateEffect({factor: 0});
    readonly #monitors: number;
    #cancel: (() => void) | null = null;
    #color: Color | null = null;
    #gone = false;

    /** `tell` hears the colour each time it is another. */
    constructor(tell: (color: Color) => void, timers: Timers, log: LogOnce) {
        this.#tell = tell;
        this.#timers = timers;
        this.#log = log;
        this.#wallpaper = new BlurredWallpaper('efny-menubar-backdrop', () => this.#lookIn(SETTLE_MS));
        this.#wallpaper.plain.add_effect(this.#drawn);
        const lay = () => this.#wallpaper.lay({y: 0, height: BAR});
        this.#monitors = Main.layoutManager.connect('monitors-changed', log.guard('failed:backdrop', 'laying out the backdrop', lay));
        lay();
    }

    /** Null until it is known. */
    get color(): Color | null {
        return this.#color;
    }

    /** The bar is there, or not. */
    show(there: boolean): void {
        this.#wallpaper.actor.visible = there;
        if (there) this.#lookIn(SETTLE_MS);
    }

    destroy(): void {
        this.#gone = true;
        this.#cancel?.();
        Main.layoutManager.disconnect(this.#monitors);
        this.#wallpaper.destroy();
    }

    #lookIn(ms: number): void {
        if (this.#gone) return;
        this.#cancel?.();
        this.#cancel = this.#timers.later(ms, this.#log.guard('failed:look', 'looking at the wallpaper', () => {
            this.#cancel = null;
            this.#look();
            if (!this.#cancel && this.#wallpaper.slideshow) this.#lookIn(SLIDESHOW_MS);
        }));
    }

    #look(): void {
        // Without the bar there is nobody to tell.
        if (!this.#wallpaper.actor.visible) return;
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
