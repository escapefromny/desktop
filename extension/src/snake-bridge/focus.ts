/**
 * Headless Shell <-> snake focus bridge.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * Tracks focused-window transitions, deduplicates FocusChanged calls by
 * window, retries late-registering apps up to `MAX_RETRIES`, debounces
 * snake's `MenusChanged` signal, and supports explicit `refocus()` for
 * `efny-menubar` when its D-Bus monitor comes online.
 */

import {Debouncer, type Timer} from '../cabbie/debounce.js';
import {sameWindow, type FocusedWindow} from './focus-key.js';
import {Latest} from './latest.js';
import {needsRetry, type MenuResponse} from './wire.js';

export const MAX_RETRIES = 5; // 5 retries × 2s = 10s total
export const RETRY_MS = 2000;
export const MENUS_CHANGED_DEBOUNCE_MS = 250;

/** The fields of a focused Meta.Window sent in snake's FocusChanged call. */
export interface FocusSnapshot {
    appId: string;
    title: string;
    windowId: number;
    pid: number;
    busName: string;
    menubarPath: string;
    appMenuPath: string;
    appActionsPath: string;
    winActionsPath: string;
    wmClass: string;
}

export interface FocusBridgePorts {
    readonly timer: Timer;
    currentWindow(): FocusSnapshot | null;
    sendFocus(win: FocusSnapshot): Promise<string>;
    log(message: string): void;
}

export class FocusBridge {
    readonly #ports: FocusBridgePorts;
    readonly #focusCalls = new Latest();
    readonly #menusChanged: Debouncer;
    #started = false;
    #lastFocus: FocusedWindow | null = null;
    #retryHandle: number | null = null;
    #retryCount = 0;

    constructor(ports: FocusBridgePorts) {
        this.#ports = ports;
        this.#menusChanged = new Debouncer(ports.timer, MENUS_CHANGED_DEBOUNCE_MS, () => {
            if (!this.#started) return;
            this.#ports.log('MenusChanged (debounced), refreshing');
            this.#lastFocus = null;
            this.#sync(false);
        });
    }

    /** Begins tracking and sends the currently focused window, if any. */
    start(): void {
        if (this.#started) return;
        this.#started = true;
        this.#sync(false);
    }

    /** Stops tracking, cancels timers, and invalidates any in-flight call. */
    stop(): void {
        this.#started = false;
        this.#cancelRetry();
        this.#menusChanged.cancel();
        this.#focusCalls.invalidate();
        this.#lastFocus = null;
        this.#retryCount = 0;
    }

    /** Called when GNOME Shell's `notify::focus-window` fires. */
    onFocusChanged(): void {
        if (!this.#started) return;
        this.#sync(false);
    }

    /** Called when snake emits `MenusChanged`. */
    menusChanged(): void {
        if (!this.#started) return;
        this.#menusChanged.trigger();
    }

    /** Re-sends the focused window to snake (e.g. when efny-menubar starts listening). */
    refocus(): void {
        if (!this.#started) return;
        this.#menusChanged.cancel();
        this.#lastFocus = null;
        this.#sync(false);
    }

    #cancelRetry(): void {
        if (this.#retryHandle !== null) {
            this.#ports.timer.cancel(this.#retryHandle);
            this.#retryHandle = null;
        }
    }

    #sync(isRetry: boolean): void {
        if (!this.#started) return;

        const win = this.#ports.currentWindow();
        this.#cancelRetry();

        if (!win) {
            this.#menusChanged.cancel();
            this.#focusCalls.invalidate();
            this.#lastFocus = null;
            this.#retryCount = 0;
            return;
        }

        const focused: FocusedWindow = {windowId: win.windowId, busName: win.busName};
        if (!isRetry) {
            if (sameWindow(this.#lastFocus, focused)) return;
            this.#menusChanged.cancel();
            this.#retryCount = 0;
        } else if (!sameWindow(this.#lastFocus, focused)) {
            this.#menusChanged.cancel();
            this.#retryCount = 0;
        }

        this.#lastFocus = focused;
        this.#ports.log(
            `Focus: ${win.title} (${win.appId}) wm_class=${win.wmClass} bus=${win.busName} wid=${win.windowId} pid=${win.pid}`,
        );

        void this.#focusCalls.run(
            () => this.#ports.sendFocus(win),
            json => {
                const response = JSON.parse(json) as MenuResponse;
                if (this.#started && needsRetry(response) && this.#retryCount < MAX_RETRIES) {
                    this.#retryCount++;
                    this.#retryHandle = this.#ports.timer.schedule(RETRY_MS, () => {
                        this.#retryHandle = null;
                        this.#sync(true);
                    });
                }
            },
            e => this.#ports.log(`FocusChanged error: ${e}`),
            () => this.#ports.log(`FocusChanged outcome for ${win.appId} superseded, dropped`),
        );
    }
}
