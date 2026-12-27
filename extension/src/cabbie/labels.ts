/**
 * Menu labels for cabbie's feature flags and enum setting values.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * Names are from keys.md §Features and settings; meanings from cabbie's
 * shipped modmaps. Names the daemon reports that are not listed here get a
 * label derived from the name, so a newer daemon still gets a usable menu.
 */

const FEATURE_LABELS: Readonly<Record<string, string>> = {
    macos_globals: 'macOS global shortcuts',
    terminal_ergo: 'Terminal shortcuts',
    finder_mods: 'Finder-style file manager keys',
    enter_to_rename: 'Enter renames in file managers',
    browser_shortcuts: 'Browser shortcuts',
    vscode_shortcuts: 'VS Code shortcuts',
    dialog_ergo: 'Dialog shortcuts',
    level3_left_alt: 'Left Alt as AltGr (level 3)',
    user_a: 'User flag A',
    user_b: 'User flag B',
    user_c: 'User flag C',
    user_d: 'User flag D',
    user_e: 'User flag E',
    user_f: 'User flag F',
};

const CHOICE_LABELS: Readonly<Record<string, Readonly<Record<string, string>>>> = {
    capslock_mode: {
        caps: 'Caps Lock',
        caps_and_cmd: 'Tap for Caps Lock, hold for Cmd',
        cmd: 'Cmd',
        esc_and_cmd: 'Tap for Escape, hold for Cmd',
        esc_and_lctrl: 'Tap for Escape, hold for Ctrl',
        esc_and_lctrl_role_swap: 'Tap for Escape, hold for Ctrl; Left Ctrl is Caps Lock',
        lctrl_role_swap: 'Ctrl; Left Ctrl is Caps Lock',
    },
    option_chars: {
        off: 'Off',
        us: 'U.S.',
        abc: 'ABC Extended',
    },
};

/** `browser_shortcuts` → `Browser shortcuts`: the fallback for unknown names. */
export function derivedLabel(name: string): string {
    const spaced = name.replace(/_/g, ' ');
    return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}

function lookup(table: Readonly<Record<string, string>> | undefined, key: string): string | null {
    return table !== undefined && Object.hasOwn(table, key) ? table[key] : null;
}

export function featureLabel(name: string): string {
    return lookup(FEATURE_LABELS, name) ?? derivedLabel(name);
}

/** The label for `value` of the enum setting `setting`. */
export function choiceLabel(setting: string, value: string): string {
    const table = Object.hasOwn(CHOICE_LABELS, setting) ? CHOICE_LABELS[setting] : undefined;
    return lookup(table, value) ?? derivedLabel(value);
}
