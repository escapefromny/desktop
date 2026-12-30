/**
 * What the dock shows, in order along its main axis (DK-9): Show Apps
 * (unless `dock-show-apps-button` is off, DK-31), pinned favorites,
 * running apps that are not pinned, then (when there are any to show) a
 * separator and the recent apps that are neither pinned nor running
 * (`AppFacts.recent`, from `recent.ts`), then a separator and Trash. A
 * separator only follows something: with no Show Apps tile and no app
 * before it, it is left out, so the dock never starts with one.
 *
 * Stack tiles (`stack`) are not made here: `stacks/placement.ts` puts them
 * between the last separator and Trash (DK-42) in the list this makes.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

export type DockItem =
    | {kind: 'show-apps'; key: string}
    | {kind: 'app'; key: string; appId: string; pinned: boolean; running: boolean}
    | {kind: 'separator'; key: string}
    | {kind: 'trash'; key: string}
    /** The Applications stack (`stack:apps`) or a folder stack (`stack:<resolved path>`), DK-40. */
    | {kind: 'stack'; key: string; stack: 'applications'}
    | {kind: 'stack'; key: string; stack: 'folder'; path: string};

export interface AppFacts {
    /** Pinned favorites in their saved order, installed apps only. */
    favorites: readonly string[];
    /**
     * The shell's running apps (`Shell.AppSystem.get_running()`), in any
     * order: apps in state RUNNING. An app that is still starting (state
     * STARTING: launched, no window yet) is not in the list, so a
     * launching favorite gets its running dot when its first window maps.
     */
    running: readonly string[];
    /** Recent apps to show, newest first (`recentToShow`); empty while `dock-show-recent` is off. */
    recent?: readonly string[];
}

/** The key of an app's tile. */
export function appKey(appId: string): string {
    return `app:${appId}`;
}

/**
 * Running apps that are not pinned, in a stable order: the order of the
 * last list with apps that stopped dropped and newly running apps
 * appended. The shell's own running list is sorted by recent use, which
 * would shuffle icons every time focus changes.
 */
export function orderRunning(previous: readonly string[], running: readonly string[],
    favorites: readonly string[]): string[] {
    const pinned = new Set(favorites);
    const live = new Set(running);
    const kept = previous.filter(id => live.has(id) && !pinned.has(id));
    const seen = new Set(kept);
    for (const id of running) {
        if (pinned.has(id) || seen.has(id)) continue;
        seen.add(id);
        kept.push(id);
    }
    return kept;
}

/**
 * The full item list. `runningOrder` is the result of `orderRunning`.
 * `showApps`: the Show Apps tile leads the list (`dock-show-apps-button`).
 * A favorite listed twice appears once.
 */
export function buildItems(facts: AppFacts, runningOrder: readonly string[], showApps = true): DockItem[] {
    const live = new Set(facts.running);
    const items: DockItem[] = showApps ? [{kind: 'show-apps', key: 'show-apps'}] : [];
    const shown = new Set<string>();
    const addApp = (appId: string, pinned: boolean) => {
        if (shown.has(appId)) return;
        shown.add(appId);
        items.push({kind: 'app', key: appKey(appId), appId, pinned, running: live.has(appId)});
    };
    for (const id of facts.favorites) addApp(id, true);
    for (const id of runningOrder) addApp(id, false);

    const recent = (facts.recent ?? []).filter(id => !shown.has(id));
    if (recent.length > 0) {
        if (items.length > 0) items.push({kind: 'separator', key: 'separator:recent'});
        for (const id of recent) addApp(id, false);
    }

    if (items.length > 0) items.push({kind: 'separator', key: 'separator:trash'});
    items.push({kind: 'trash', key: 'trash'});
    return items;
}

/** The identity of a list: same keys in the same order means the same slots. */
export function itemKeys(items: readonly DockItem[]): string {
    return items.map(i => i.key).join('\n');
}

/** True when two lists differ only in running state (indicators only change). */
export function sameSlots(a: readonly DockItem[], b: readonly DockItem[]): boolean {
    return itemKeys(a) === itemKeys(b);
}
