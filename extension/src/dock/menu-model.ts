/**
 * What a dock item's right-click menu holds, in macOS's order (plan
 * "Right-click menu, as macOS's"):
 *
 *   app       its windows by title (only with more than one), its own
 *             actions (`[Desktop Action]` entries), Options (Keep in Dock,
 *             Open at Login, Show in Files), then Show All Windows, Hide
 *             and Quit while it runs, Open while it does not
 *   Show Apps Open
 *   Trash     Open, Empty Trash (insensitive while the trash is empty)
 *   stack     its choices, Options and Open (`stacks/stack-menu.ts`)
 *   separator no menu
 *
 * Sections are separated by one separator; empty sections leave none.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * The shell layer gathers `MenuFacts`, renders the entries with
 * `PopupMenu` and carries out the commands.
 */

import type {AppState} from './click.js';
import type {DockItem} from './model.js';
import type {StackItem} from './stacks/placement.js';
import {stackMenu, type StackMenuCommand, type StackMenuTarget} from './stacks/stack-menu.js';

export interface MenuWindow {
    /** The window's stable id (`get_stable_sequence`), creation order. */
    id: number;
    title: string;
    focused: boolean;
}

export interface MenuAction {
    /** The action's id in the `.desktop` file (`Desktop Action <id>`). */
    id: string;
    name: string;
}

export interface AppMenuFacts {
    name: string;
    state: AppState;
    /** The app's normal windows (skip-taskbar ones left out). */
    windows: readonly MenuWindow[];
    actions: readonly MenuAction[];
    /** A favorite (pinned in the dock). */
    pinned: boolean;
    /** It has a `.desktop` file (not a window-backed app): it can be pinned, autostarted and shown in Files. */
    hasDesktopFile: boolean;
    /** The favorites list can be written. */
    favoritesWritable: boolean;
    /** An enabled autostart file exists for it. */
    openAtLogin: boolean;
}

export type MenuCommand =
    | {kind: 'activate-window'; window: number}
    | {kind: 'launch-action'; action: string}
    | {kind: 'toggle-keep'}
    | {kind: 'toggle-login'}
    | {kind: 'show-in-files'}
    | {kind: 'show-all-windows'}
    | {kind: 'hide'}
    | {kind: 'quit'}
    | {kind: 'open'}
    | {kind: 'open-trash'}
    | {kind: 'empty-trash'}
    | {kind: 'show-app-grid'}
    | StackMenuCommand;

/** Whether `cmd` launches an app that is in `state` (Open, or an action of a stopped app). */
export function commandLaunches(cmd: MenuCommand, state: AppMenuFacts['state']): boolean {
    return state === 'stopped' && (cmd.kind === 'open' || cmd.kind === 'launch-action');
}

/**
 * Whether the overview is closed after `cmd` has run: the commands that
 * open or raise a window (an app's action such as New Window, Open, Show
 * in Files, the Trash's Open), as a click does (`performClick`) and as the
 * shell's own app menu does, so the window is not left behind the
 * overview. A window picked from the menu closes it itself
 * (`Main.activateWindow`); the rest leave it as it is.
 */
export function commandClosesOverview(cmd: MenuCommand): boolean {
    switch (cmd.kind) {
    case 'launch-action':
    case 'open':
    case 'show-in-files':
    case 'open-trash':
    case 'stack-show-in-files':
    case 'stack-open':
        return true;
    default:
        return false;
    }
}

export type MenuEntry =
    | {kind: 'item'; label: string; command: MenuCommand; checked?: boolean; sensitive?: boolean}
    | {kind: 'separator'}
    /** A section's title: a separator line with text (not an item, never picked). */
    | {kind: 'title'; label: string}
    | {kind: 'submenu'; label: string; items: readonly MenuEntry[]};

export const LABELS = {
    options: 'Options',
    keep: 'Keep in Dock',
    login: 'Open at Login',
    showInFiles: 'Show in Files',
    showAll: 'Show All Windows',
    hide: 'Hide',
    quit: 'Quit',
    open: 'Open',
    emptyTrash: 'Empty Trash',
} as const;

/** Joins non-empty sections with one separator between each. */
export function joinSections(sections: readonly (readonly MenuEntry[])[]): MenuEntry[] {
    const out: MenuEntry[] = [];
    for (const section of sections) {
        if (section.length === 0) continue;
        if (out.length > 0) out.push({kind: 'separator'});
        out.push(...section);
    }
    return out;
}

/** A window's menu label: its title, or the app's name when it has none. */
export function windowLabel(title: string, appName: string): string {
    const t = title.trim();
    return t.length > 0 ? t : appName;
}

export function appMenu(f: AppMenuFacts): MenuEntry[] {
    const running = f.state !== 'stopped';
    const windows: MenuEntry[] = running && f.windows.length > 1
        ? [...f.windows].sort((a, b) => a.id - b.id).map(w => ({
            kind: 'item' as const,
            label: windowLabel(w.title, f.name),
            command: {kind: 'activate-window' as const, window: w.id},
            checked: w.focused,
        }))
        : [];
    const actions: MenuEntry[] = f.actions
        .filter(a => a.name.trim().length > 0)
        .map(a => ({kind: 'item' as const, label: a.name, command: {kind: 'launch-action' as const, action: a.id}}));
    const options: MenuEntry[] = [];
    if (f.hasDesktopFile) {
        options.push({
            kind: 'item', label: LABELS.keep, command: {kind: 'toggle-keep'},
            checked: f.pinned, sensitive: f.favoritesWritable,
        });
        options.push({kind: 'item', label: LABELS.login, command: {kind: 'toggle-login'}, checked: f.openAtLogin});
        options.push({kind: 'item', label: LABELS.showInFiles, command: {kind: 'show-in-files'}});
    }
    const optionsSection: MenuEntry[] = options.length > 0
        ? [{kind: 'submenu', label: LABELS.options, items: options}]
        : [];
    const last: MenuEntry[] = running
        ? [
            {kind: 'item', label: LABELS.showAll, command: {kind: 'show-all-windows'}},
            {kind: 'item', label: LABELS.hide, command: {kind: 'hide'}, sensitive: f.windows.length > 0},
            {kind: 'item', label: LABELS.quit, command: {kind: 'quit'}},
        ]
        : [{kind: 'item', label: LABELS.open, command: {kind: 'open'}}];
    return joinSections([windows, actions, optionsSection, last]);
}

export function trashMenu(full: boolean): MenuEntry[] {
    return joinSections([
        [{kind: 'item', label: LABELS.open, command: {kind: 'open-trash'}}],
        [{kind: 'item', label: LABELS.emptyTrash, command: {kind: 'empty-trash'}, sensitive: full}],
    ]);
}

export function showAppsMenu(): MenuEntry[] {
    return [{kind: 'item', label: LABELS.open, command: {kind: 'show-app-grid'}}];
}

/**
 * The menu for `item`, or null when it has none (a separator, an app
 * whose facts cannot be read, a stack with no target). `appFacts` is asked
 * only for app items, `stackTarget` only for stacks.
 */
export function menuFor(item: DockItem, appFacts: (appId: string) => AppMenuFacts | null,
    trashFull: boolean, stackTarget?: (item: StackItem) => StackMenuTarget | null): MenuEntry[] | null {
    switch (item.kind) {
    case 'app': {
        const facts = appFacts(item.appId);
        return facts ? appMenu(facts) : null;
    }
    case 'trash': return trashMenu(trashFull);
    case 'show-apps': return showAppsMenu();
    case 'stack': {
        const target = stackTarget?.(item) ?? null;
        return target ? stackMenu(target) : null;
    }
    default: return null;
    }
}

/** Every command in `entries`, submenus included, in order. */
export function commandsOf(entries: readonly MenuEntry[]): MenuCommand[] {
    const out: MenuCommand[] = [];
    for (const e of entries) {
        if (e.kind === 'item') out.push(e.command);
        else if (e.kind === 'submenu') out.push(...commandsOf(e.items));
    }
    return out;
}
