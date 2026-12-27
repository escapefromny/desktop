/**
 * Icons as the program wants them: a file path. Themed icons are looked up
 * in the shell's one lookup theme (`icon-fit-shell.ts`), at the size the
 * program draws them largest.
 */

import Gio from 'gi://Gio';

import {theme} from './icon-fit-shell.js';

/** Big enough for a magnified tile or a grid cell at 2x. */
export const ICON_LOOKUP_SIZE = 256;

/** The file behind `gicon`, or '' when it has none (the program draws its fallback then). */
export function pathOf(gicon: Gio.Icon | null | undefined): string {
    if (!gicon) return '';
    try {
        if (gicon instanceof Gio.FileIcon) return gicon.get_file().get_path() ?? '';
        return theme().lookup_by_gicon(gicon as never, ICON_LOOKUP_SIZE, 0)?.get_filename() ?? '';
    } catch {
        return '';
    }
}

/** The file of the theme's icon `name`, or ''. */
export function themed(name: string): string {
    return pathOf(Gio.ThemedIcon.new(name));
}
