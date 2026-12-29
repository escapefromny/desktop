/**
 * What the program's dock shows: pinned favorites, running apps once
 * settled, recent apps, Show Apps, stacks and Trash (`controller.ts` with
 * `makeShellEnv`), told to the program as tiles, a config, and a page per
 * stack.
 *
 * Every stack is watched while it is a tile: a change re-tells its tile
 * (its face) and its page. Pages are read asynchronously (thumbnails); a
 * read that a newer one replaced, or that finishes after `destroy()`, is
 * dropped. Signals, the idle, the watches and their cancellables, the
 * controller, the trash, the recent-apps watch and the stacks all go in
 * `destroy()`.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import type {LogOnce} from '../program/log-once.js';
import {dragOf} from './arrange.js';
import {type DockController, startController} from './controller.js';
import {rereadTheme} from './icon-fit-shell.js';
import {pathOf, themed} from './icons-shell.js';
import type {DockItem} from './model.js';
import {idOf, stackPage} from './pages-shell.js';
import type {HostMessage} from './protocol-host.js';
import type {Config, Face, Tile} from './protocol-tiles.js';
import {DockRecent} from './recent-watch.js';
import {CONFIG_KEYS, ICON_NORMALIZE_SKIP_KEY} from './settings.js';
import {favoritesWritable, lookOf, makeShellApps, makeShellEnv, stateOf} from './shell-env.js';
import {APPLICATIONS_GLYPH_ICON, applicationsTileContent} from './stacks/apps-model.js';
import {DockStacks, readStackEntries, type StackViewItem} from './stacks/dock-stacks.js';
import {readApplicationsStack} from './stacks/keys.js';
import {APPLICATIONS_STACK_KEY} from './stacks/placement.js';
import {folderFace} from './stacks/tile-icon.js';
import {appTile, configOf, faceOf, type IconFace} from './tiles-model.js';
import {DockTrash} from './trash.js';

type Source = {connect(signal: string, callback: (...args: never[]) => unknown): number; disconnect(id: number): void};

interface Watched {
    stop: () => void;
    cancellable: Gio.Cancellable;
    /** The last `stack` message made for it, and the items behind its page (for `open-item`). */
    told: Extract<HostMessage, {type: 'stack'}> | null;
    items: Map<string, StackViewItem>;
}

export class DockContent {
    readonly apps = makeShellApps();
    readonly trash: DockTrash;
    readonly stacks: DockStacks;
    readonly #settings: Gio.Settings;
    readonly #send: (m: HostMessage) => void;
    readonly #log: LogOnce;
    readonly #recent: DockRecent;
    readonly #signals: [Source, number][] = [];
    readonly #watched = new Map<string, Watched>();
    #controller: DockController | null = null;
    #items: readonly DockItem[] = [];
    #tiles: readonly Tile[] = [];
    #idle = 0;
    #destroyed = false;

    /** `send` gets every change for the program; `launched` hears of an app the dock (or a stack) launched. */
    constructor(settings: Gio.Settings, send: (m: HostMessage) => void, launched: (app: Shell.App) => void, log: LogOnce) {
        this.#settings = settings;
        this.#send = send;
        this.#log = log;
        const line = (text: string) => log.line(text);
        const made: (() => void)[] = [];
        try {
            this.trash = new DockTrash(() => this.#later(), line);
            made.push(() => this.trash.destroy());
            this.#recent = new DockRecent(settings, line);
            made.push(() => this.#recent.destroy());
            this.stacks = new DockStacks(line, launched);
            made.push(() => this.stacks.destroy());
            for (const key of CONFIG_KEYS) this.#on(settings, `changed::${key}`, () => this.#send(this.config()));
            this.#on(St.TextureCache.get_default(), 'icon-theme-changed', () => {
                rereadTheme();
                this.#controller?.refresh();
                for (const key of this.#watched.keys()) this.#tellStack(key);
            });
            this.#on(Shell.AppSystem.get_default(), 'installed-changed', () => rereadTheme());
            const env = {
                ...makeShellEnv(settings as never, this.apps),
                stacks: () => this.stacks.sync(readStackEntries(settings), readApplicationsStack(settings)),
            };
            this.#controller = startController(env, {
                show: items => this.#shown(items),
                destroy: () => {},
            }, line);
        } catch (e) {
            for (const undo of made.reverse()) undo();
            this.#disconnect();
            throw e;
        }
    }

    config(): Extract<HostMessage, {type: 'config'}> {
        const config: Config = configOf(this.#settings);
        return {type: 'config', ...config};
    }

    get tiles(): readonly Tile[] {
        return this.#tiles;
    }

    get items(): readonly DockItem[] {
        return this.#items;
    }

    /** Tells the tiles as they are: the program showed an order nothing came of. */
    retell(): void {
        this.#tellTiles();
    }

    /** The whole state but the screen, for a program that has just matched: config, tiles, every page made. */
    whole(): HostMessage[] {
        const out: HostMessage[] = [this.config(), {type: 'tiles', tiles: [...this.#tiles]}];
        for (const w of this.#watched.values()) if (w.told) out.push(w.told);
        return out;
    }

    item(key: string): DockItem | null {
        return this.#items.find(i => i.key === key) ?? null;
    }

    /** The item behind `id` in the stack `key`'s last page. */
    stackItem(key: string, id: string): StackViewItem | null {
        return this.#watched.get(key)?.items.get(id) ?? null;
    }

    destroy(): void {
        if (this.#destroyed) return;
        this.#destroyed = true;
        this.#disconnect();
        if (this.#idle) GLib.source_remove(this.#idle);
        this.#idle = 0;
        this.#controller?.stop();
        this.#controller = null;
        for (const w of this.#watched.values()) {
            w.stop();
            w.cancellable.cancel();
        }
        this.#watched.clear();
        this.stacks.destroy();
        this.#recent.destroy();
        this.trash.destroy();
    }

    #on(source: unknown, signal: string, run: () => void): void {
        const s = source as Source;
        this.#signals.push([s, s.connect(signal, this.#log.guard(`failed:${signal}`, `following ${signal}`, () => run()))]);
    }

    #disconnect(): void {
        for (const [source, id] of this.#signals) source.disconnect(id);
        this.#signals.length = 0;
    }

    /** Tells the tiles again from an idle (a trash or stack change: their faces). */
    #later(): void {
        if (this.#idle || this.#destroyed) return;
        this.#idle = GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            this.#idle = 0;
            try {
                this.#tellTiles();
            } catch (e) {
                this.#log.once('failed:tiles', () => `telling the tiles failed: ${e}`);
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    #shown(items: readonly DockItem[]): void {
        this.#items = items;
        this.#watch(items.filter(i => i.kind === 'stack').map(i => i.key));
        this.#tellTiles();
    }

    #tellTiles(): void {
        if (this.#destroyed) return;
        const skip = this.#settings.get_strv(ICON_NORMALIZE_SKIP_KEY);
        this.#tiles = this.#items.flatMap(item => this.#tileOf(item, skip));
        this.#send({type: 'tiles', tiles: [...this.#tiles]});
    }

    #tileOf(item: DockItem, skip: readonly string[]): Tile[] {
        const app = item.kind === 'app' ? this.apps.resolve(item.appId) : null;
        const drag = dragOf(item, {favoritesWritable: favoritesWritable(), windowBacked: app?.is_window_backed() ?? false});
        switch (item.kind) {
        case 'separator':
            return [{kind: 'separator', key: item.key}];
        case 'stack': {
            const face = this.#face(item.key);
            const snap = this.stacks.stack(item.key);
            return face && snap ? [{kind: 'stack', key: item.key, name: snap.label, face, drag}] : [];
        }
        default: {
            const look = lookOf(item, this.apps, () => this.trash.iconName);
            return [appTile(item.key, {
                name: look.name,
                icon: pathOf(look.gicon) || themed('application-x-executable'),
                state: app ? stateOf(app) : 'stopped',
                fitId: look.fitId,
                files: app !== null && !app.is_window_backed() && app.get_app_info() !== null,
                drag,
            }, skip)];
        }
        }
    }

    #face(key: string): Face | null {
        const snap = this.stacks.stack(key);
        if (!snap) return null;
        let face: IconFace<Gio.Icon>;
        if (snap.kind === 'folder') {
            face = folderFace(snap);
        } else {
            const content = applicationsTileContent(snap.choices.display, snap.items);
            face = content.kind === 'pile'
                ? {kind: 'pile', dimmed: false, icons: content.items.map(i => i.gicon ?? Gio.ThemedIcon.new('application-x-executable'))}
                : {kind: 'folder', dimmed: false, icon: Gio.ThemedIcon.new('folder'), glyph: Gio.ThemedIcon.new(APPLICATIONS_GLYPH_ICON)};
        }
        return faceOf(face, pathOf, {folder: themed('folder'), item: themed('text-x-generic')});
    }

    /** Watches exactly the stacks in `keys`; a new one's page is read at once. */
    #watch(keys: readonly string[]): void {
        for (const [key, w] of [...this.#watched]) {
            if (keys.includes(key)) continue;
            w.stop();
            w.cancellable.cancel();
            this.#watched.delete(key);
        }
        for (const key of keys) {
            if (this.#watched.has(key)) continue;
            const w: Watched = {stop: () => {}, cancellable: new Gio.Cancellable(), told: null, items: new Map()};
            this.#watched.set(key, w);
            w.stop = this.stacks.watch(key, () => {
                if (key === APPLICATIONS_STACK_KEY) rereadTheme();
                this.#later();
                this.#tellStack(key);
            });
            this.#tellStack(key);
        }
    }

    /** Reads the stack's page again and sends it; an older read still running is dropped. */
    #tellStack(key: string): void {
        const w = this.#watched.get(key);
        const snap = this.stacks.stack(key);
        if (!w || !snap || this.#destroyed) return;
        w.cancellable.cancel();
        const cancellable = w.cancellable = new Gio.Cancellable();
        const items = new Map(snap.items.map(i => [idOf(i), i] as const));
        stackPage(snap, cancellable).then(made => {
            if (cancellable.is_cancelled() || this.#destroyed || this.#watched.get(key) !== w) return;
            const message: Extract<HostMessage, {type: 'stack'}> = {type: 'stack', ...made};
            w.told = message;
            w.items = items;
            this.#send(message);
        }).catch(e => {
            if (!cancellable.is_cancelled()) this.#log.once('failed:page', () => `reading the page of ${key} failed: ${e}`);
        });
    }
}
