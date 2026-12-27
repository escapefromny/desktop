/**
 * Open at Login: an app opens at login when `~/.config/autostart` (the
 * user config dir's `autostart`) holds an enabled desktop file with the
 * app's id as its name (the XDG autostart spec; GNOME also honours
 * `X-GNOME-Autostart-enabled`). Turning it on re-enables the user's own
 * file there if there is one, or else writes a copy of the app's desktop
 * file; turning it off removes the file only when it is that copy, and
 * otherwise switches the user's own file off in place (`autostartToggle`).
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * The shell layer reads and writes the files.
 */

const MAIN_GROUP = '[Desktop Entry]';
/** The key the dock adds to switch a user's own entry off in place. */
const ENABLED_KEY = 'X-GNOME-Autostart-enabled';

/** A GKeyFile boolean: `true`/`1` or `false`/`0` (case-insensitive here, as gnome-session reads them), else null. */
function keyBool(value: string | null): boolean | null {
    const v = value?.toLowerCase();
    if (v === 'true' || v === '1') return true;
    if (v === 'false' || v === '0') return false;
    return null;
}

/** Whether a main-group line switches the entry off: `Hidden=true` or `X-GNOME-Autostart-enabled=false` (or `1`/`0`). */
function offLine(line: string): boolean {
    const m = /^\s*([A-Za-z0-9-]+)\s*=\s*(.*?)\s*$/.exec(line);
    if (!m) return false;
    if (m[1] === 'Hidden') return keyBool(m[2]) === true;
    if (m[1] === ENABLED_KEY) return keyBool(m[2]) === false;
    return false;
}

/** The autostart file's path for an app id (`org.example.App.desktop`), or null for an id that is not a plain file name. */
export function autostartPath(configDir: string, appId: string): string | null {
    if (!appId.endsWith('.desktop') || appId.includes('/') || appId === '.desktop' || appId.startsWith('.')) return null;
    return `${configDir.replace(/\/+$/, '')}/autostart/${appId}`;
}

/** The `[Desktop Entry]` group's lines (without the header), or null when there is none. */
function mainGroup(lines: readonly string[]): {from: number; to: number} | null {
    const from = lines.findIndex(l => l.trim() === MAIN_GROUP);
    if (from === -1) return null;
    let to = from + 1;
    while (to < lines.length && !/^\s*\[.*\]\s*$/.test(lines[to])) to++;
    return {from: from + 1, to};
}

/** The value of `key` in the main group (last one wins, as GKeyFile), or null. Localised keys (`key[xx]`) do not count. */
export function mainValue(text: string, key: string): string | null {
    const lines = text.split(/\r?\n/);
    const group = mainGroup(lines);
    if (!group) return null;
    let value: string | null = null;
    for (let i = group.from; i < group.to; i++) {
        const m = /^\s*([A-Za-z0-9-]+)\s*=\s*(.*?)\s*$/.exec(lines[i]);
        if (m && m[1] === key) value = m[2];
    }
    return value;
}

/**
 * Whether an autostart file's text (null: no file) starts the app at
 * login: it must exist and have a main group, and neither `Hidden=true`
 * nor `X-GNOME-Autostart-enabled=false`.
 */
export function autostartEnabled(text: string | null): boolean {
    if (text === null) return false;
    if (!mainGroup(text.split(/\r?\n/))) return false;
    if (keyBool(mainValue(text, 'Hidden')) === true) return false;
    if (keyBool(mainValue(text, ENABLED_KEY)) === false) return false;
    return true;
}

/**
 * The autostart copy of an app's desktop file: the same text with every
 * main-group line that switches it off (`Hidden=true`,
 * `X-GNOME-Autostart-enabled=false`) removed, so the copy is enabled.
 * Lines that are already "on" (`Hidden=false`) stay. Null when the text
 * has no main group (not a desktop file).
 */
export function autostartCopy(source: string): string | null {
    const lines = source.split(/\r?\n/);
    const group = mainGroup(lines);
    if (!group) return null;
    const kept = lines.filter((line, i) => i < group.from || i >= group.to || !offLine(line));
    let text = kept.join('\n');
    if (!text.endsWith('\n')) text += '\n';
    return text;
}

/**
 * An enabled desktop file switched off in place: `X-GNOME-Autostart-enabled=false`
 * added after the main group's last line (the last value wins), the rest of
 * the text unchanged, so turning it back on (`autostartCopy`) gives the
 * same text again. Null when the text has no main group.
 */
export function autostartSwitchedOff(text: string): string | null {
    const lines = text.split(/\r?\n/);
    const group = mainGroup(lines);
    if (!group) return null;
    let at = group.to;
    while (at > group.from && lines[at - 1].trim() === '') at--;
    lines.splice(at, 0, `${ENABLED_KEY}=false`);
    return lines.join('\n');
}

/** What toggling Open at Login does to the autostart file. */
export type AutostartStep =
    | {kind: 'remove'}
    | {kind: 'write'; text: string}
    | {kind: 'fail'; reason: string};

/**
 * What toggling Open at Login does, given the autostart file's text
 * (null: there is none) and a reader for the app's own desktop file:
 *
 * - an enabled file that is exactly the dock's copy of the app's desktop
 *   file (`autostartCopy`) is removed (the app no longer opens at login);
 * - any other enabled file is the user's (or the app's own "start at
 *   login" option's): it is switched off in place (`autostartSwitchedOff`),
 *   so its text, custom `Exec` included, comes back when it is turned on
 *   again;
 * - an existing file that is switched off (`Hidden=true`,
 *   `X-GNOME-Autostart-enabled=false`, as "Startup Applications" leaves an
 *   unticked entry) is the user's own: it is re-enabled in place, its own
 *   text with only the off keys removed, so a custom `Exec` survives;
 * - only when there is no file is the app's desktop file copied there;
 * - an existing file that is not a desktop file is left alone.
 */
export function autostartToggle(existing: string | null, appSource: () => string | null): AutostartStep {
    if (existing !== null && autostartEnabled(existing)) {
        const source = appSource();
        if (source !== null && existing === autostartCopy(source)) return {kind: 'remove'};
        // Enabled means it has a main group, so this is never null.
        return {kind: 'write', text: autostartSwitchedOff(existing)!};
    }
    if (existing !== null) {
        const text = autostartCopy(existing);
        return text === null
            ? {kind: 'fail', reason: 'the autostart file is not a desktop file; left as it is'}
            : {kind: 'write', text};
    }
    const source = appSource();
    const text = source === null ? null : autostartCopy(source);
    return text === null ? {kind: 'fail', reason: "cannot read the app's desktop file"} : {kind: 'write', text};
}
