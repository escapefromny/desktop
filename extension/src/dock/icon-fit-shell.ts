/**
 * Shared icon lookup theme for the dock host: one `St.IconTheme` kept for
 * the shell's life so info objects handed out never outlive their theme,
 * re-read when the icon theme changes.
 */

import type Gio from 'gi://Gio';
import St from 'gi://St';

/** What normalization needs to know about an item's icon. */
export interface FitSource {
    /** The icon the tile shows; null when it has none. */
    gicon: Gio.Icon | null;
    /** The id the skip list names: an app id, `show-apps` or `trash`. */
    fitId: string;
}

let sharedTheme: St.IconTheme | null = null;

/** The lookup theme: made on first use, kept for the shell's life. */
export function theme(): St.IconTheme {
    return sharedTheme ??= new St.IconTheme();
}

/** After an icon theme change: makes the lookup theme (if made) re-read the theme name and its directories. */
export function rereadTheme(): void {
    const t = sharedTheme;
    t?.set_search_path(t.get_search_path() ?? []);
}
