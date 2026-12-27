/**
 * Where stack tiles go in the dock's item list (DK-42): between the last
 * separator and Trash, the Applications stack first (when its switch is
 * on), then the folder stacks in `dock-stacks` order. DK-38's rule holds:
 * a separator only follows something, so a dock with nothing before its
 * stacks is `[stacks…, Trash]`.
 *
 * The controller calls `placeStacks` on the list `buildItems` makes.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import type {DockItem} from '../model.js';
import type {StackEntry} from './entries.js';

/** The Applications stack's item key. */
export const APPLICATIONS_STACK_KEY = 'stack:apps';

export type StackItem = Extract<DockItem, {kind: 'stack'}>;

/** A dock item, stacks included (the stack tiles are `DockItem`s). */
export type PlacedItem = DockItem;

/** A folder stack's item key: `stack:` and its resolved path. */
export function folderStackKey(resolvedPath: string): string {
    return `stack:${resolvedPath}`;
}

/** The stacks the dock shows, as the shell reads them from the settings. */
export interface StackFacts {
    /** The Applications stack leads the stacks (`dock-stacks-show-applications`). */
    applications: boolean;
    /** The folder stacks in `dock-stacks` order (`parseStacks`). */
    folders: readonly StackEntry[];
}

/** The stack items in dock order. */
export function stackItems(showApplications: boolean, folders: readonly StackEntry[]): StackItem[] {
    const out: StackItem[] = showApplications
        ? [{kind: 'stack', key: APPLICATIONS_STACK_KEY, stack: 'applications'}]
        : [];
    const seen = new Set<string>();
    for (const f of folders) {
        if (seen.has(f.resolvedPath)) continue;
        seen.add(f.resolvedPath);
        out.push({kind: 'stack', key: folderStackKey(f.resolvedPath), stack: 'folder', path: f.resolvedPath});
    }
    return out;
}

/**
 * `items` (from `buildItems`) with `stacks` right before Trash, which ends
 * the list; with no Trash, at the end. The separator before Trash, when
 * there is one, then sits before the stacks; with nothing before them
 * there is none. A new array; `items` is not changed.
 */
export function placeStacks(items: readonly DockItem[], stacks: readonly StackItem[]): PlacedItem[] {
    let at = items.length;
    for (let i = items.length - 1; i >= 0; i--) {
        if (items[i].kind === 'trash') {
            at = i;
            break;
        }
    }
    return [...items.slice(0, at), ...stacks, ...items.slice(at)];
}
