/**
 * `Status()` parsing into the "Mac keys" menu model, and `SetSetting`
 * variant typing.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * Input is the `a{sv}` dict after `GLib.Variant.recursiveUnpack()`.
 */

import {choiceLabel, featureLabel} from './labels.js';

export interface FeatureItem {
    name: string;
    label: string;
    on: boolean;
}

export interface Choice {
    value: string;
    label: string;
}

export interface ChoiceGroup {
    /** Setting name, e.g. `capslock_mode`. */
    name: string;
    label: string;
    /** Allowed values in the daemon's display order. */
    choices: Choice[];
    /** Current value; null when the daemon reports none of the choices. */
    value: string | null;
}

export interface MacKeysModel {
    /** The daemon's own enabled state; null when Status() lacks a boolean. */
    enabled: boolean | null;
    /** Every feature flag, sorted by name. */
    features: FeatureItem[];
    /** The enum settings the menu offers, in `MENU_SETTINGS` order. */
    choiceGroups: ChoiceGroup[];
}

/** Enum settings shown as radio items, with their menu labels. */
export const MENU_SETTINGS: readonly (readonly [name: string, label: string])[] = [
    ['capslock_mode', 'Caps Lock'],
    ['option_chars', 'Option key characters'],
];

function isRecord(v: unknown): v is Record<string, unknown> {
    return typeof v === 'object' && v !== null && !Array.isArray(v);
}

/**
 * Builds the menu model from an unpacked `Status()` dict. Returns null when
 * `raw` is not a dict. Entries of the wrong type are skipped rather than
 * failing the whole menu, so a daemon that adds or retypes an unrelated key
 * cannot hide the menu.
 */
export function parseStatus(raw: unknown): MacKeysModel | null {
    if (!isRecord(raw)) return null;

    const features: FeatureItem[] = [];
    if (isRecord(raw.features)) {
        for (const [name, on] of Object.entries(raw.features)) {
            if (typeof on === 'boolean') {
                features.push({name, label: featureLabel(name), on});
            }
        }
    }
    features.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));

    const allChoices = isRecord(raw.setting_choices) ? raw.setting_choices : {};
    const settings = isRecord(raw.settings) ? raw.settings : {};
    const choiceGroups: ChoiceGroup[] = [];
    for (const [name, label] of MENU_SETTINGS) {
        const choices = allChoices[name];
        if (!Array.isArray(choices) || choices.length === 0) continue;
        if (!choices.every(c => typeof c === 'string')) continue;
        const current = settings[name];
        const value =
            typeof current === 'string' && choices.includes(current) ? current : null;
        choiceGroups.push({
            name,
            label,
            choices: choices.map(c => ({value: c, label: choiceLabel(name, c)})),
            value,
        });
    }

    const enabled = typeof raw.enabled === 'boolean' ? raw.enabled : null;
    return {enabled, features, choiceGroups};
}

/** How the enable toggle looks, and what clicking it does. */
export interface ToggleView {
    label: string;
    checked: boolean;
    /**
     * `preference` flips the persisted "Mac keys" preference; `reapply`
     * leaves it alone and sends it to the daemon again.
     */
    action: 'preference' | 'reapply';
}

export const TOGGLE_LABEL = 'Enable Mac keys';
export const PAUSED_LABEL = 'Mac keys paused';

/**
 * The enable toggle. The check mark follows the daemon's state when it reports
 * one. When the daemon disagrees with the preference (an emergency release
 * turned it off, or something else turned it on), clicking sends the
 * preference again instead of flipping it.
 */
export function toggleView(preference: boolean, daemonEnabled: boolean | null): ToggleView {
    if (daemonEnabled === null || daemonEnabled === preference) {
        return {label: TOGGLE_LABEL, checked: preference, action: 'preference'};
    }
    if (preference) return {label: PAUSED_LABEL, checked: false, action: 'reapply'};
    return {label: TOGGLE_LABEL, checked: true, action: 'reapply'};
}

/** The variant `SetSetting` takes: `s` for enums, `b` for booleans. */
export type SettingVariant =
    | {signature: 's'; value: string}
    | {signature: 'b'; value: boolean};

export function settingVariant(value: unknown): SettingVariant {
    if (typeof value === 'string') return {signature: 's', value};
    if (typeof value === 'boolean') return {signature: 'b', value};
    throw new TypeError(`SetSetting takes a string or boolean, got ${typeof value}`);
}
