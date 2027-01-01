/**
 * What the program's dock does when it is used: clicks, menus and their
 * commands, a stack's items and folders, files dropped on an app, tiles
 * dragged along the dock or off it. Messages
 * arrive outside any input event, so raising and launching take
 * `get_current_time_roundtrip()` (else GNOME only marks the window as
 * wanting attention).
 *
 * The host has checked each message against what it last sent (`checks.ts`)
 * before it comes here. A folder read inside a stack is answered only if
 * it is still the latest for that stack, the program that asked is still
 * the one running, and the host has not stopped.
 */

import Gio from 'gi://Gio';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import type {LogOnce} from '../program/log-once.js';
import {arranged, type Rearrangement, removed} from './arrange.js';
import {clickAction, performClick} from './click.js';
import type {DockContent} from './content-shell.js';
import {fileManager} from './gio-async.js';
import {appMenuFacts, runMenuCommand} from './menu-commands.js';
import {type MenuCommand, menuFor} from './menu-model.js';
import {showAppsStep} from './overview-model.js';
import {overviewPage, runOverviewStep} from './overview-shell.js';
import {idOf, subfolderPage} from './pages-shell.js';
import type {HostMessage} from './protocol-host.js';
import type {ProgramMessage} from './protocol-program.js';
import {changeFavorites, stateOf} from './shell-env.js';
import {isAppItem, type StackViewItem} from './stacks/dock-stacks.js';
import {stackMenuPort, type StackMenuPort} from './stacks/stack-menu-shell.js';

const now = () => global.display.get_current_time_roundtrip();

export class DockActions {
    readonly #content: DockContent;
    readonly #send: (m: HostMessage) => void;
    readonly #log: LogOnce;
    readonly #menus: StackMenuPort;
    /** The run of the program the folder reads are for: a new run (or the end) drops them. */
    #generation = 0;
    readonly #folders = new Map<string, {cancellable: Gio.Cancellable; items: Map<string, StackViewItem>}>();

    constructor(settings: Gio.Settings, content: DockContent, send: (m: HostMessage) => void, log: LogOnce) {
        this.#content = content;
        this.#send = send;
        this.#log = log;
        this.#menus = stackMenuPort(settings, content.stacks, text => log.line(text));
    }

    /** The app `app` was launched by the dock: the program bounces its tile. */
    launched(app: Shell.App): void {
        this.#send({type: 'launched', key: `app:${app.get_id()}`});
    }

    /** The program went (or a new one came): what was asked of the old one is dropped. */
    forget(): void {
        this.#generation++;
        for (const f of this.#folders.values()) f.cancellable.cancel();
        this.#folders.clear();
    }

    destroy(): void {
        this.forget();
    }

    /** Carries out `m` (already checked). Never throws: failures are logged once per kind. */
    run(m: ProgramMessage): void {
        try {
            this.#run(m);
        } catch (e) {
            this.#log.once(`action:${m.type}`, () => `carrying out ${m.type} failed: ${e}`);
        }
    }

    #run(m: ProgramMessage): void {
        switch (m.type) {
        case 'click': this.#click(m.key); break;
        case 'ask-menu': this.#menu(m.key); break;
        case 'command': this.#command(m.key, m.command as unknown as MenuCommand); break;
        case 'open-item': this.#openItem(m.key, m.id); break;
        case 'enter-folder': this.#enterFolder(m.key, m.uri, m.title); break;
        case 'show-folder':
            fileManager('ShowFolders', m.uri, m.uri, text => this.#log.line(text));
            Main.overview.hide();
            break;
        case 'show-apps': runOverviewStep(showAppsStep(overviewPage(), false)); break;
        case 'drop-files': this.#dropFiles(m.key, m.files); break;
        case 'arrange': this.#rearrange(arranged(this.#content.items, m.key, m.before)); break;
        case 'remove': this.#rearrange(removed(this.#content.items, m.key)); break;
        case 'hello':
        case 'pong':
        // The host's own (`backdrop-shell.ts`).
        case 'shape':
            break;
        }
    }

    /** Raises a running app's most recent window, or launches it. */
    #raise(app: Shell.App): void {
        if (app.get_windows().length > 0) app.activate_window(null, now());
        else app.activate_full(-1, now());
    }

    #click(key: string): void {
        const item = this.#content.item(key);
        if (!item) return;
        const app = item.kind === 'app' ? this.#content.apps.resolve(item.appId) : null;
        if (item.kind === 'app' && !app) return;
        performClick(clickAction(item, Main.overview.visible, () => {
            const ids = app!.get_windows().filter(w => !w.is_skip_taskbar()).map(w => w.get_stable_sequence());
            const focus = global.display.focus_window?.get_stable_sequence() ?? null;
            return {
                state: stateOf(app!),
                focused: Shell.WindowTracker.get_default().focus_app === app,
                windows: ids,
                focusedWindow: focus !== null && ids.includes(focus) ? focus : null,
            };
        }), {
            activateApp: () => this.#raise(app!),
            activateWindow: seq => {
                const win = app!.get_windows().find(w => w.get_stable_sequence() === seq);
                if (win) Main.activateWindow(win, now());
            },
            showAppGrid: () => runOverviewStep(showAppsStep(overviewPage(), true)),
            hideOverview: () => Main.overview.hide(),
            openTrash: () => this.#content.trash.open(),
            launched: () => this.launched(app!),
        });
    }

    #menu(key: string): void {
        const item = this.#content.item(key);
        if (!item) return;
        const facts = (id: string) => {
            const app = this.#content.apps.resolve(id);
            return app ? appMenuFacts(app) : null;
        };
        const entries = menuFor(item, facts, this.#content.trash.full, i => this.#menus.target(i));
        if (entries) this.#send({type: 'menu', key, entries});
    }

    #command(key: string, command: MenuCommand): void {
        const item = this.#content.item(key);
        if (!item) return;
        runMenuCommand(command, item, {
            apps: this.#content.apps, trash: this.#content.trash, stacks: this.#menus, time: now,
            log: text => this.#log.line(text), launched: app => this.launched(app),
        });
    }

    #openItem(key: string, id: string): void {
        const item = this.#content.stackItem(key, id) ?? this.#folders.get(key)?.items.get(id) ?? null;
        if (!item) return;
        const app = isAppItem(item) ? item.app : null;
        if (app && app.get_windows().length > 0) {
            this.#raise(app);
            Main.overview.hide();
        } else {
            this.#content.stacks.activate(key, item);
        }
    }

    #enterFolder(key: string, uri: string, title: string): void {
        this.#folders.get(key)?.cancellable.cancel();
        const cancellable = new Gio.Cancellable();
        const entry = {cancellable, items: new Map<string, StackViewItem>()};
        this.#folders.set(key, entry);
        const generation = this.#generation;
        const current = () => generation === this.#generation && this.#folders.get(key) === entry && !cancellable.is_cancelled();
        subfolderPage(key, title, uri, this.#content.stacks.readSubfolder(key, uri, cancellable), cancellable).then(made => {
            if (!current()) return;
            entry.items = new Map(made.items.map(i => [idOf(i), i] as const));
            this.#send({type: 'subfolder', page: made.page});
        }).catch(e => {
            if (current()) this.#log.once('failed:subfolder', () => `reading ${uri} failed: ${e}`);
        });
    }

    /** The program shows the new order already: with nothing changed, it is told the old one again. */
    #rearrange(to: Rearrangement | null): void {
        let done = false;
        try {
            done = to !== null && (to.kind === 'favorites' ? changeFavorites(to.change) : this.#menus.rearrange(to));
        } finally {
            if (!done) this.#content.retell();
        }
    }

    #dropFiles(key: string, files: readonly string[]): void {
        const item = this.#content.item(key);
        const app = item?.kind === 'app' ? this.#content.apps.resolve(item.appId) : null;
        // (The cast: Shell's typings carry a second copy of Gio's.)
        const info = app?.get_app_info() as unknown as Gio.AppInfo | null | undefined;
        if (!app || !info) return;
        const stopped = stateOf(app) === 'stopped';
        const context = global.create_app_launch_context(now(), -1);
        info.launch(files.map(f => Gio.File.new_for_path(f)), context as never);
        if (stopped) this.launched(app);
    }
}
