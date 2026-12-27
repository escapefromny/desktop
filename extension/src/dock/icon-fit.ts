/**
 * Icon normalization skip list (`dock-icon-normalize-skip`): the dock
 * program normalizes icon art itself unless the host marks a tile as
 * skipped. Pure logic: no `gi://` imports.
 */

/** The ids the skip list names: as written and without `.desktop`. */
export function skipped(id: string, skip: readonly string[]): boolean {
    const bare = (s: string) => s.endsWith('.desktop') ? s.slice(0, -'.desktop'.length) : s;
    return skip.some(s => bare(s) === bare(id));
}
