/**
 * The shell side of the dock's right-click menu: the facts `menu-model.ts`
 * builds an app's menu from, and carrying out what was picked. Public
 * shell APIs only (DK-3): `Shell.App`, `AppFavorites` (read only; Keep in
 * Dock writes the `favorite-apps` key, DK-14), `Main.overview` (through
 * `overview-shell.ts`, and its `hide()` after a command that opens a
 * window, DK-25), `Main.activateWindow`, GIO. A stack's own commands go
 * to `CommandContext.stacks`.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import type Shell from 'gi://Shell';
import * as AppFavorites from 'resource:///org/gnome/shell/ui/appFavorites.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {autostartEnabled, autostartPath, autostartToggle} from './autostart.js';
import {deleteFile, fileManager, readSmallText, writeText} from './gio-async.js';
import type {AppMenuFacts, MenuCommand} from './menu-model.js';
import {commandClosesOverview, commandLaunches} from './menu-model.js';
import type {DockItem} from './model.js';
import {showAllWindowsStep, showAppsStep} from './overview-model.js';
import {overviewPage, runOverviewStep} from './overview-shell.js';
import type {ShellApps} from './shell-env.js';
import {changeFavorites, favoritesWritable, stateOf} from './shell-env.js';
import type {StackItem} from './stacks/placement.js';
import type {StackMenuCommand} from './stacks/stack-menu.js';
import type {DockTrash} from './trash.js';

type Log = (message: string) => void;

export interface CommandContext {
    apps: ShellApps;
    trash: DockTrash;
    log: Log;
    /** The command launched the stopped `app` (for the opening bounce). */
    launched(app: Shell.App): void;
    /** Carries out a stack menu's own commands (`stacks/stack-menu-shell.ts`). */
    stacks?: {run(cmd: StackMenuCommand, item: StackItem): void};
    /**
     * The time to raise and launch with. Without it, the current event's
     * (the in-shell dock's menus run inside their click). The dock
     * program's host runs commands outside any input event, where that
     * time is 0 and GNOME would only mark the window as wanting attention,
     * so it passes `get_current_time_roundtrip()`.
     */
    time?(): number;
}

/** The app's `.desktop` file, or null for a window-backed app. */
function desktopInfo(app: Shell.App): Gio.DesktopAppInfo | null {
    if (app.is_window_backed()) return null;
    const info = app.get_app_info() as unknown as Gio.DesktopAppInfo | null;
    return info?.get_filename() ? info : null;
}

function normalWindows(app: Shell.App) {
    return app.get_windows().filter(w => !w.is_skip_taskbar());
}

function loginPath(app: Shell.App): string | null {
    return autostartPath(GLib.get_user_config_dir(), app.get_id());
}

export function appMenuFacts(app: Shell.App): AppMenuFacts {
    const info = desktopInfo(app);
    const focus = global.display.focus_window;
    const path = info ? loginPath(app) : null;
    return {
        name: app.get_name() ?? app.get_id(),
        state: stateOf(app),
        windows: normalWindows(app).map(w => ({
            id: w.get_stable_sequence(),
            title: w.get_title() ?? '',
            focused: w === focus,
        })),
        actions: info ? info.list_actions().map(id => ({id, name: info.get_action_name(id) ?? ''})) : [],
        pinned: AppFavorites.getAppFavorites().isFavorite(app.get_id()),
        hasDesktopFile: info !== null && path !== null,
        favoritesWritable: favoritesWritable(),
        openAtLogin: path !== null && autostartEnabled(readSmallText(path)),
    };
}

/** Toggles Open at Login; what to write or remove is `autostartToggle`'s, this only does the I/O. */
async function toggleLogin(app: Shell.App): Promise<void> {
    const info = desktopInfo(app);
    const path = loginPath(app);
    if (!info || !path) return;
    const file = Gio.File.new_for_path(path);
    const step = autostartToggle(readSmallText(path), () => readSmallText(info.get_filename()!));
    if (step.kind === 'remove') await deleteFile(file, null);
    else if (step.kind === 'write') await writeText(file, step.text);
    else throw new Error(`${path}: ${step.reason}`);
}

/**
 * Shows the app's desktop file in the file manager (`ShowItems`), or, if
 * that fails, the file's folder opened with its default handler.
 */
function showInFiles(path: string, log: Log): void {
    const file = Gio.File.new_for_path(path);
    fileManager('ShowItems', file.get_uri(), file.get_parent()?.get_uri() ?? file.get_uri(), log);
}

function runAppCommand(cmd: MenuCommand, app: Shell.App, ctx: CommandContext): void {
    const launches = commandLaunches(cmd, stateOf(app));
    switch (cmd.kind) {
    case 'activate-window': {
        const win = normalWindows(app).find(w => w.get_stable_sequence() === cmd.window);
        if (win) Main.activateWindow(win, ctx.time?.());
        break;
    }
    case 'launch-action':
        app.launch_action(cmd.action, ctx.time?.() ?? global.get_current_time(), -1);
        break;
    case 'toggle-keep': {
        const appId = app.get_id();
        changeFavorites(AppFavorites.getAppFavorites().isFavorite(appId)
            ? {kind: 'remove', appId}
            : {kind: 'add', appId, pos: -1});
        break;
    }
    case 'toggle-login':
        toggleLogin(app).catch(e => ctx.log(`[escapefromny] dock: Open at Login for ${app.get_id()} failed: ${e}`));
        break;
    case 'show-in-files': {
        const path = desktopInfo(app)?.get_filename();
        if (path) showInFiles(path, ctx.log);
        break;
    }
    case 'show-all-windows':
        runOverviewStep(showAllWindowsStep(overviewPage()));
        break;
    case 'hide':
        for (const w of normalWindows(app)) if (w.can_minimize()) w.minimize();
        break;
    case 'quit':
        app.request_quit();
        break;
    case 'open':
        if (ctx.time) app.activate_full(-1, ctx.time());
        else app.activate();
        break;
    default:
        break;
    }
    if (launches) ctx.launched(app);
}

/**
 * Carries out a menu command picked on `item`, then closes the overview if
 * the command opens a window (`commandClosesOverview`). Never throws:
 * failures go to the log.
 */
export function runMenuCommand(cmd: MenuCommand, item: DockItem, ctx: CommandContext): void {
    try {
        switch (cmd.kind) {
        case 'open-trash': ctx.trash.open(); break;
        case 'empty-trash': ctx.trash.confirmEmpty(); return;
        case 'show-app-grid': runOverviewStep(showAppsStep(overviewPage(), false)); return;
        case 'stack-sort': case 'stack-order': case 'stack-display': case 'stack-view':
        case 'stack-remove': case 'stack-show-in-files': case 'stack-open':
            if (item.kind !== 'stack') return;
            ctx.stacks?.run(cmd, item);
            break;
        default: {
            if (item.kind !== 'app') return;
            const app = ctx.apps.resolve(item.appId);
            if (!app) {
                ctx.log(`[escapefromny] dock: no app ${item.appId}`);
                return;
            }
            runAppCommand(cmd, app, ctx);
        }
        }
        if (commandClosesOverview(cmd)) Main.overview.hide();
    } catch (e) {
        ctx.log(`[escapefromny] dock: menu command ${cmd.kind} failed: ${e}`);
    }
}
