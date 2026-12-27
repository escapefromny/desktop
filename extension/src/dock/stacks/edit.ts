/**
 * Writing `dock-stacks` (DK-40): one pure function takes the stored value
 * and an edit and returns the new value, so the stack menu and the
 * preferences page change the list the same way. The caller writes the
 * result back as `aa{ss}`.
 *
 * - A stack is named by its resolved path (`StackEntry.resolvedPath`,
 *   which the item key `stack:<path>` carries). An edit of a folder that is
 *   not shown, or with a value outside the field's choices, changes nothing.
 * - Choice edits change only the shown entry's own fields: every other
 *   field (ones this code does not know included), the stored form of the
 *   path (the `xdg:download` token stays a token) and every other entry,
 *   ignored ones included, are kept as they are.
 * - Set sort also sets the order to the new field's own order (DK-41);
 *   choosing the field already in effect changes nothing (only a new
 *   Sort by resets Order).
 * - Remove and move take the folder's ignored duplicates with it, so a
 *   removed stack does not come back as its duplicate and a moved one keeps
 *   its choices. Entries that name no folder stay where they are.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import {findStack, type RawStack, normalizePath, parseStacks, rawStacks, resolveStackPath, isDownloadDir, type StackEnv} from './entries.js';
import {
    defaultOrder, FIELD, folderDefaults, SORT_FIELDS, SORT_ORDERS, STACK_DISPLAYS, STACK_VIEWS,
    type SortField, type SortOrder, type StackDisplay, type StackView,
} from './keys.js';

export type StackEdit =
    | {kind: 'set-sort'; path: string; sort: SortField}
    | {kind: 'set-order'; path: string; order: SortOrder}
    | {kind: 'set-display'; path: string; display: StackDisplay}
    | {kind: 'set-view'; path: string; view: StackView}
    /** Append a folder (an absolute path) with its defaults written out; nothing if it is already a stack. */
    | {kind: 'add'; path: string}
    | {kind: 'remove'; path: string}
    /** Move a stack to position `to` among the shown stacks (clamped). */
    | {kind: 'move'; path: string; to: number};

/** The new stored value after `edit`. Always a fresh array of fresh entries. */
export function editStacks(value: unknown, edit: StackEdit, env: StackEnv): RawStack[] {
    const raw = rawStacks(value);
    switch (edit.kind) {
    case 'set-sort':
        if (!SORT_FIELDS.includes(edit.sort)) return raw;
        if (findStack(raw, edit.path, env)?.sort === edit.sort) return raw;
        return setFields(raw, edit.path, env,
            {[FIELD.sort]: edit.sort, [FIELD.order]: defaultOrder(edit.sort)});
    case 'set-order':
        if (!SORT_ORDERS.includes(edit.order)) return raw;
        return setFields(raw, edit.path, env, {[FIELD.order]: edit.order});
    case 'set-display':
        if (!STACK_DISPLAYS.includes(edit.display)) return raw;
        return setFields(raw, edit.path, env, {[FIELD.display]: edit.display});
    case 'set-view':
        if (!STACK_VIEWS.includes(edit.view)) return raw;
        return setFields(raw, edit.path, env, {[FIELD.view]: edit.view});
    case 'add':
        return add(raw, edit.path, env);
    case 'remove':
        return raw.filter(r => resolveStackPath(r[FIELD.path], env) !== edit.path);
    case 'move':
        return move(raw, edit.path, edit.to, env);
    }
}

/** Whether two stored values are the same list (field order inside an entry aside). */
export function sameStacks(a: readonly RawStack[], b: readonly RawStack[]): boolean {
    if (a.length !== b.length) return false;
    return a.every((x, i) => {
        const y = b[i];
        const keys = Object.keys(x);
        return keys.length === Object.keys(y).length && keys.every(k => Object.hasOwn(y, k) && y[k] === x[k]);
    });
}

function setFields(raw: RawStack[], path: string, env: StackEnv, fields: Record<string, string>): RawStack[] {
    const entry = parseStacks(raw, env).find(e => e.resolvedPath === path);
    if (!entry) return raw;
    return raw.map((r, i) => (i === entry.index ? {...r, ...fields} : r));
}

function add(raw: RawStack[], path: string, env: StackEnv): RawStack[] {
    const resolved = normalizePath(path);
    if (resolved === null || parseStacks(raw, env).some(e => e.resolvedPath === resolved)) return raw;
    const d = folderDefaults(isDownloadDir(resolved, env));
    return [...raw, {
        [FIELD.path]: resolved, [FIELD.sort]: d.sort, [FIELD.order]: d.order,
        [FIELD.display]: d.display, [FIELD.view]: d.view,
    }];
}

function move(raw: RawStack[], path: string, to: number, env: StackEnv): RawStack[] {
    if (!parseStacks(raw, env).some(e => e.resolvedPath === path)) return raw;
    const moving = (r: RawStack) => resolveStackPath(r[FIELD.path], env) === path;
    const group = raw.filter(moving);
    const rest = raw.filter(r => !moving(r));
    const shown = parseStacks(rest, env);
    const at = Number.isFinite(to) ? Math.max(0, Math.floor(to)) : shown.length;
    const before = at < shown.length ? shown[at].index : rest.length;
    return [...rest.slice(0, before), ...group, ...rest.slice(before)];
}
