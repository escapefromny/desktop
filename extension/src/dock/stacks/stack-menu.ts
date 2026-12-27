/**
 * A stack tile's right-click menu, laid out as macOS's (plan "Right-click
 * menu"): four titled sections, each with a check on the current choice,
 * then Options, then Open:
 *
 *   Sort by          Name, Date Modified, Date Created, Kind
 *   Order            Ascending, Descending
 *   Display as       Folder, Stack
 *   View content as  Fan, Grid, List
 *   ---
 *   Options >        Remove from Dock, Show in Files
 *   ---
 *   Open “<name>”
 *
 * The Applications stack (S8) has the same layout: Sort by holds Name only
 * (apps sort by name only, DK-40; the section stays so every stack's menu
 * reads the same and says how it is sorted), Options holds Remove from Dock
 * only, and it ends there: it is not a folder, so it has no Open item
 * (DK-51).
 *
 * A folder that is missing or unreadable keeps its choices (they are
 * stored settings and can still be changed) and Remove from Dock; Show in
 * Files and Open are insensitive (its hover label says why).
 *
 * `stackCommandAction` turns a picked command into what the shell does:
 * a settings write (folder stacks through `editStacks`, DK-40; the
 * Applications stack's own keys), a FileManager1 call, or nothing. A choice
 * already in effect (stored, or the default of a field not stored) writes
 * nothing: re-choosing the current Sort by keeps Order (DK-41, K1-01); a
 * new Sort by resets it.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import type {MenuEntry} from '../menu-model.js';
import {editStacks, sameStacks, type StackEdit} from './edit.js';
import {findStack, rawStacks, type RawStack, type StackEnv} from './entries.js';
import {type FolderStatus, isDimmed} from './folder-state.js';
import {
    type ApplicationsStackConfig, applicationsKeyFor, SHOW_APPLICATIONS_KEY, SORT_FIELDS, SORT_ORDERS,
    STACK_DISPLAYS, STACK_VIEWS, type SortField, type SortOrder, type StackChoices, type StackDisplay, type StackView,
} from './keys.js';
import type {StackItem} from './placement.js';

export type StackMenuCommand =
    | {kind: 'stack-sort'; sort: SortField}
    | {kind: 'stack-order'; order: SortOrder}
    | {kind: 'stack-display'; display: StackDisplay}
    | {kind: 'stack-view'; view: StackView}
    | {kind: 'stack-remove'}
    | {kind: 'stack-show-in-files'}
    | {kind: 'stack-open'};

/** What a stack's menu is made from. */
export type StackMenuTarget =
    /** `available`: the folder can be read (not missing, not a file, not unreadable). */
    | {kind: 'folder'; name: string; choices: StackChoices; available: boolean}
    | {kind: 'applications'; choices: StackChoices};

export const STACK_LABELS = {
    sortBy: 'Sort by',
    order: 'Order',
    displayAs: 'Display as',
    viewAs: 'View content as',
    options: 'Options',
    remove: 'Remove from Dock',
    showInFiles: 'Show in Files',
} as const;

export const SORT_LABELS: Readonly<Record<SortField, string>> = {
    'name': 'Name', 'date-modified': 'Date Modified', 'date-created': 'Date Created', 'kind': 'Kind',
};
export const ORDER_LABELS: Readonly<Record<SortOrder, string>> = {ascending: 'Ascending', descending: 'Descending'};
export const DISPLAY_LABELS: Readonly<Record<StackDisplay, string>> = {folder: 'Folder', stack: 'Stack'};
export const VIEW_LABELS: Readonly<Record<StackView, string>> = {fan: 'Fan', grid: 'Grid', list: 'List'};

/** A folder stack's menu target from what its stack shows now. */
export function folderMenuTarget(s: {name: string; status: FolderStatus; choices: StackChoices}): StackMenuTarget {
    return {kind: 'folder', name: s.name, choices: {...s.choices}, available: !isDimmed(s.status)};
}

/** The Applications stack's menu target from its keys (`readApplicationsStack`). */
export function applicationsMenuTarget(config: ApplicationsStackConfig): StackMenuTarget {
    return {kind: 'applications', choices: {sort: 'name', order: config.order, display: config.display, view: config.view}};
}

/** The last item's label, with macOS's quotes: Open “Downloads”. */
export function openLabel(name: string): string {
    return `Open “${name}”`;
}

/** A titled section: the title, then one checked item per value (the current one checked). */
function section<T extends string>(title: string, values: readonly T[], labels: Readonly<Record<T, string>>,
    current: T, command: (value: T) => StackMenuCommand): MenuEntry[] {
    return [
        {kind: 'title', label: title},
        ...values.map(v => ({kind: 'item' as const, label: labels[v], command: command(v), checked: v === current})),
    ];
}

export function stackMenu(target: StackMenuTarget): MenuEntry[] {
    const {choices} = target;
    const apps = target.kind === 'applications';
    const sorts: readonly SortField[] = apps ? ['name'] : SORT_FIELDS;
    const options: MenuEntry[] = [{kind: 'item', label: STACK_LABELS.remove, command: {kind: 'stack-remove'}}];
    if (!apps) {
        options.push({
            kind: 'item', label: STACK_LABELS.showInFiles, command: {kind: 'stack-show-in-files'},
            sensitive: target.available,
        });
    }
    const open: MenuEntry[] = apps ? [] : [
        {kind: 'separator'},
        {kind: 'item', label: openLabel(target.name), command: {kind: 'stack-open'}, sensitive: target.available},
    ];
    return [
        ...section(STACK_LABELS.sortBy, sorts, SORT_LABELS, apps ? 'name' : choices.sort, sort => ({kind: 'stack-sort', sort})),
        ...section(STACK_LABELS.order, SORT_ORDERS, ORDER_LABELS, choices.order, order => ({kind: 'stack-order', order})),
        ...section(STACK_LABELS.displayAs, STACK_DISPLAYS, DISPLAY_LABELS, choices.display,
            display => ({kind: 'stack-display', display})),
        ...section(STACK_LABELS.viewAs, STACK_VIEWS, VIEW_LABELS, choices.view, view => ({kind: 'stack-view', view})),
        {kind: 'separator'},
        {kind: 'submenu', label: STACK_LABELS.options, items: options},
        ...open,
    ];
}

/** Whether `kind` names one of the stack menu's own commands. */
export function isStackCommand(cmd: {kind: string}): cmd is StackMenuCommand {
    return cmd.kind.startsWith('stack-');
}

/** A settings write the shell carries out. */
export type StackWrite =
    | {kind: 'stacks'; value: RawStack[]}
    | {kind: 'string'; key: string; value: string}
    | {kind: 'boolean'; key: string; value: boolean};

export type StackCommandAction =
    | {kind: 'write'; write: StackWrite}
    /** FileManager1 `ShowItems` on the folder: its parent opens with the folder selected. */
    | {kind: 'show-items'; path: string}
    /** FileManager1 `ShowFolders` on the folder: the folder opens. */
    | {kind: 'show-folders'; path: string}
    | {kind: 'none'};

/** What a command acts on: the settings as stored now. */
export interface StackStore {
    /** `dock-stacks` as stored (unpacked). */
    stacks: unknown;
    env: StackEnv;
    applications: ApplicationsStackConfig;
}

function folderEdit(cmd: StackMenuCommand, path: string): StackEdit | null {
    switch (cmd.kind) {
    case 'stack-sort': return {kind: 'set-sort', path, sort: cmd.sort};
    case 'stack-order': return {kind: 'set-order', path, order: cmd.order};
    case 'stack-display': return {kind: 'set-display', path, display: cmd.display};
    case 'stack-view': return {kind: 'set-view', path, view: cmd.view};
    case 'stack-remove': return {kind: 'remove', path};
    default: return null;
    }
}

/** Whether `cmd` picks the choice `entry` already has in effect (stored, or its default when none is stored). */
function inEffect(cmd: StackMenuCommand, entry: StackChoices | null): boolean {
    if (!entry) return false;
    switch (cmd.kind) {
    case 'stack-sort': return cmd.sort === entry.sort;
    case 'stack-order': return cmd.order === entry.order;
    case 'stack-display': return cmd.display === entry.display;
    case 'stack-view': return cmd.view === entry.view;
    default: return false;
    }
}

function folderAction(cmd: StackMenuCommand, path: string, store: StackStore): StackCommandAction {
    if (cmd.kind === 'stack-show-in-files') return {kind: 'show-items', path};
    if (cmd.kind === 'stack-open') return {kind: 'show-folders', path};
    const edit = folderEdit(cmd, path);
    if (!edit || inEffect(cmd, findStack(store.stacks, path, store.env))) return {kind: 'none'};
    const value = editStacks(store.stacks, edit, store.env);
    return sameStacks(rawStacks(store.stacks), value) ? {kind: 'none'} : {kind: 'write', write: {kind: 'stacks', value}};
}

function applicationsAction(cmd: StackMenuCommand, apps: ApplicationsStackConfig): StackCommandAction {
    const set = (field: 'order' | 'display' | 'view', value: string, allowed: readonly string[]): StackCommandAction =>
        value === apps[field] || !allowed.includes(value)
            ? {kind: 'none'}
            : {kind: 'write', write: {kind: 'string', key: applicationsKeyFor(field), value}};
    switch (cmd.kind) {
    case 'stack-order': return set('order', cmd.order, SORT_ORDERS);
    case 'stack-display': return set('display', cmd.display, STACK_DISPLAYS);
    case 'stack-view': return set('view', cmd.view, STACK_VIEWS);
    case 'stack-remove':
        return apps.show ? {kind: 'write', write: {kind: 'boolean', key: SHOW_APPLICATIONS_KEY, value: false}} : {kind: 'none'};
    // Name is its only sort; Show in Files and Open are not offered.
    default: return {kind: 'none'};
    }
}

/** What picking `cmd` on the stack `item` does, given the settings as stored now. */
export function stackCommandAction(cmd: StackMenuCommand, item: StackItem, store: StackStore): StackCommandAction {
    return item.stack === 'folder' ? folderAction(cmd, item.path, store) : applicationsAction(cmd, store.applications);
}
