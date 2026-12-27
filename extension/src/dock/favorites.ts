/**
 * Changes to the pinned apps, worked out on the `org.gnome.shell
 * favorite-apps` key itself. The dock writes the key directly rather than
 * through `AppFavorites.addFavorite`/`removeFavorite`, which show the
 * shell's "pinned to / unpinned from the dash" banner (DK-14); AppFavorites
 * follows the key.
 *
 * Positions count the favorites the dock shows (installed apps, as
 * `AppFavorites.getFavorites()` lists them), the same positions
 * `reorder.ts` plans with. Ids in the key that are not shown (an app not
 * installed now) are kept where they are, and no id is listed twice.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

export type FavoriteChange =
    /** Pinned at shown position `pos` (-1, or past the last: at the end). */
    | {kind: 'add'; appId: string; pos: number}
    /** Moved to shown position `pos`, counted without the app itself. */
    | {kind: 'move'; appId: string; pos: number}
    | {kind: 'remove'; appId: string};

/**
 * The key's new value after `change`, or null when it does not change
 * anything (adding a favorite, removing or moving one that is not there).
 * `shown(id)`: whether `id` is one of the favorites the dock shows.
 */
export function favoritesAfter(ids: readonly string[], shown: (id: string) => boolean,
    change: FavoriteChange): string[] | null {
    const unique = [...new Set(ids)];
    const has = unique.includes(change.appId);
    if (change.kind === 'add' && has) return null;
    if (change.kind !== 'add' && !has) return null;
    const rest = unique.filter(id => id !== change.appId);
    let next: string[];
    if (change.kind === 'remove') {
        next = rest;
    } else {
        const visible = rest.filter(shown);
        const before = change.pos >= 0 ? visible[change.pos] : undefined;
        const at = before === undefined ? rest.length : rest.indexOf(before);
        next = [...rest.slice(0, at), change.appId, ...rest.slice(at)];
    }
    return next.length === ids.length && next.every((id, i) => id === ids[i]) ? null : next;
}
