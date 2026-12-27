/**
 * The Applications stack's live model (plan "Applications stack"): the
 * installed apps from `Shell.AppSystem` (`apps-model.ts` picks and orders
 * them), read when the stack is made and again after the app system's
 * `installed-changed`. A package install or removal emits that signal
 * several times in a burst, so the signals go through the folder stacks'
 * coalescer as structure changes (DK-45: 250 ms quiet, at most 1000 ms
 * after the first): one re-read per burst, and a long burst re-reads about
 * once a second. Order, Display as and View content as come from the
 * stack's keys (`update`); a new order re-sorts the last read.
 *
 * `activate` launches one of its apps for the views (`stackAppAction`).
 * `destroy()` disconnects the signal and cancels the coalescer's timers.
 */

import Gio from 'gi://Gio';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {Timer} from '../../cabbie/debounce.js';
import {glibTimer} from '../../cabbie/dbus.js';
import {performClick} from '../click.js';
import {stateOf} from '../shell-env.js';
import {
    APPLICATIONS_FOLDER_ICON, APPLICATIONS_GLYPH_ICON, APPLICATIONS_NAME, applicationsChange, applicationsTileContent,
    arrangeApps, pickInstalled, stackAppAction,
} from './apps-model.js';
import {FolderChangeCoalescer} from './coalesce.js';
import type {ApplicationsStackConfig, StackChoices} from './keys.js';
import {APPLICATIONS_STACK_KEY} from './placement.js';
import type {TileFace} from './tile-icon.js';

/** One app in the stack, for its tile and the views. */
export interface AppStackItem {
    /** The app's id (`org.gnome.Nautilus.desktop`). */
    id: string;
    /** Its name as the app grid shows it. */
    displayName: string;
    gicon: Gio.Icon | null;
    app: Shell.App;
}

/** What the Applications stack shows now; the same fields as a folder stack's where they apply. */
export interface ApplicationsSnapshot {
    kind: 'applications';
    key: string;
    name: string;
    label: string;
    /** Always ready and never dimmed: the app system has no "missing" state. */
    status: 'ready';
    dimmed: false;
    choices: StackChoices;
    /** The apps in the stack's order. */
    items: readonly AppStackItem[];
}

const live = new Set<ApplicationsStack>();
let readsDone = 0;

/** Live Applications stacks, their signal handlers and timers, and reads done: for the smoke's probe. */
export function applicationsCounts(): {stacks: number; signals: number; timers: number; reads: number} {
    let signals = 0;
    let timers = 0;
    for (const s of live) {
        signals += s.counts.signals;
        timers += s.counts.timers;
    }
    return {stacks: live.size, signals, timers, reads: readsDone};
}

const choicesOf = (c: ApplicationsStackConfig): StackChoices => ({sort: 'name', order: c.order, display: c.display, view: c.view});

export class ApplicationsStack {
    readonly #log: (message: string) => void;
    readonly #listeners = new Set<() => void>();
    readonly #timers = new Set<number>();
    readonly #coalescer: FolderChangeCoalescer;
    readonly #system = Shell.AppSystem.get_default();
    #signalId = 0;
    #config: ApplicationsStackConfig;
    #all: AppStackItem[] = [];
    #items: AppStackItem[] = [];
    #destroyed = false;

    constructor(config: ApplicationsStackConfig, log: (message: string) => void) {
        this.#config = config;
        this.#log = log;
        const timers = this.#timers;
        const timer: Timer = {
            schedule: (ms, callback) => {
                const handle: number = glibTimer.schedule(ms, () => {
                    timers.delete(handle);
                    callback();
                });
                timers.add(handle);
                return handle;
            },
            cancel: handle => {
                if (timers.delete(handle)) glibTimer.cancel(handle);
            },
        };
        this.#coalescer = new FolderChangeCoalescer(timer, () => this.#read(), false);
        live.add(this);
        this.#signalId = this.#system.connect('installed-changed', () => this.#coalescer.event('created'));
        this.#read();
    }

    get snapshot(): ApplicationsSnapshot {
        return {
            kind: 'applications', key: APPLICATIONS_STACK_KEY, name: APPLICATIONS_NAME, label: APPLICATIONS_NAME,
            status: 'ready', dimmed: false, choices: choicesOf(this.#config), items: this.#items,
        };
    }

    get counts(): {signals: number; timers: number} {
        return {signals: this.#signalId ? 1 : 0, timers: this.#timers.size};
    }

    /** The tile's face: the folder with the app-grid glyph, or the pile of the first apps' icons. */
    face(): TileFace {
        const content = applicationsTileContent(this.#config.display, this.#items);
        if (content.kind === 'pile') {
            return {kind: 'pile', dimmed: false,
                icons: content.items.map(i => i.gicon ?? Gio.ThemedIcon.new('application-x-executable'))};
        }
        return {kind: 'folder', dimmed: false, icon: Gio.ThemedIcon.new(APPLICATIONS_FOLDER_ICON),
            glyph: Gio.ThemedIcon.new(APPLICATIONS_GLYPH_ICON)};
    }

    watch(callback: () => void): () => void {
        if (this.#destroyed) return () => {};
        this.#listeners.add(callback);
        return () => this.#listeners.delete(callback);
    }

    /** The stack's keys changed: a new order re-sorts, Display and View redraw. */
    update(config: ApplicationsStackConfig): void {
        const {resort, changed} = applicationsChange(this.#config, config);
        this.#config = config;
        if (this.#destroyed || !changed) return;
        if (resort) this.#items = arrangeApps(this.#all, config.order);
        this.#emit();
    }

    /**
     * Launches (or, running, raises) the app as a dock click on a stopped
     * app does (DK-9); `launched` hears of a launch, for the opening bounce.
     * The app is looked up again by id: it may have been removed since.
     */
    activate(item: AppStackItem, launched: (app: Shell.App) => void): void {
        const app = this.#system.lookup_app(item.id);
        if (!app) {
            this.#log(`[escapefromny] dock: no app ${item.id}`);
            return;
        }
        performClick(stackAppAction(stateOf(app)), {
            activateApp: () => app.activate(),
            activateWindow: () => {},
            showAppGrid: () => {},
            hideOverview: () => Main.overview.hide(),
            openTrash: () => {},
            launched: () => launched(app),
        });
    }

    destroy(): void {
        if (this.#destroyed) return;
        this.#destroyed = true;
        this.#coalescer.destroy();
        if (this.#signalId) this.#system.disconnect(this.#signalId);
        this.#signalId = 0;
        this.#listeners.clear();
        live.delete(this);
    }

    #read(): void {
        if (this.#destroyed) return;
        readsDone++;
        try {
            const picked = pickInstalled(this.#system.get_installed(), {
                id: info => info.get_id(),
                shouldShow: info => info.should_show(),
                lookup: id => this.#system.lookup_app(id),
            });
            this.#all = picked.map(({id, app}) => ({
                id, app,
                displayName: app.get_name() ?? id,
                // The cast: Shell's typings carry a second copy of Gio's.
                gicon: app.get_icon() as unknown as Gio.Icon | null,
            }));
            this.#items = arrangeApps(this.#all, this.#config.order);
        } catch (e) {
            this.#log(`[escapefromny] dock: reading the installed apps failed: ${e}`);
        }
        this.#emit();
    }

    #emit(): void {
        for (const listener of [...this.#listeners]) {
            try {
                listener();
            } catch (e) {
                this.#log(`[escapefromny] dock: updating the Applications stack failed: ${e}`);
            }
        }
    }
}
