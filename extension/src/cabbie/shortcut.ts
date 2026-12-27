/**
 * The "Mac keys" toggle keybinding setting.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests and
 * loads in the preferences process as well as in the shell.
 */

/** Schema key (type `as`, unbound by default) and the keybinding's name. */
export const TOGGLE_SHORTCUT_KEY = 'toggle-mac-keys';

/** The preferences entry's text for the setting's value. */
export function shortcutText(accels: readonly string[]): string {
    return accels[0] ?? '';
}

/**
 * The setting's value for the entry's text: `[]` (unbound) for blank text,
 * `[name]` when `normalize` accepts it, and null when it does not.
 * `normalize` returns the canonical accelerator name, or null for text
 * that is not an accelerator (Gtk.accelerator_parse in the preferences).
 */
export function shortcutValue(
    text: string,
    normalize: (accel: string) => string | null,
): string[] | null {
    const trimmed = text.trim();
    if (trimmed === '') return [];
    const name = normalize(trimmed);
    return name === null || name === '' ? null : [name];
}
