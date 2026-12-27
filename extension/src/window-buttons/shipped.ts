/**
 * What the window buttons ship and where it goes.
 *
 * Pure constants: no `gi://` imports. The files live in
 * `resources/window-buttons/<toolkit>/` (built into
 * `<extension>/window-buttons/<toolkit>/`) and are installed into
 * `<user config dir>/<toolkit>/escapefromny/`. A node test checks
 * `SHIPPED_FILES` against `resources/window-buttons/`.
 */

export const TOOLKITS = ['gtk-3.0', 'gtk-4.0'] as const;
export type Toolkit = typeof TOOLKITS[number];

/** The file names shipped for each toolkit; `window-buttons.css` imports the rest. */
export const SHIPPED_FILES: Readonly<Record<Toolkit, readonly string[]>> = {
    'gtk-3.0': ['window-buttons.css', 'close.svg', 'minimize.svg', 'zoom.svg'],
    'gtk-4.0': ['window-buttons.css', 'close.svg', 'minimize.svg', 'zoom.svg'],
};

/** Our directory inside each `gtk-N.0`, and the shipped tree inside the extension. */
export const OUR_DIR = 'escapefromny';
export const SHIPPED_DIR = 'window-buttons';

/** The state record, inside the user state dir. */
export const STATE_DIR = 'escapefromny';
export const STATE_FILE = 'window-buttons.json';

/** The settings key that turns the feature on. */
export const ENABLED_KEY = 'window-buttons-enabled';
