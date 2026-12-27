/**
 * The "Mac keys" Quick Settings tile: how it looks and what its menu holds.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 * `quick-settings.ts` renders a `TileView` and its `MenuEntry` list.
 */

import {PAUSED_LABEL, toggleView, type MacKeysModel} from './status.js';

export const TILE_TITLE = 'Mac keys';
/** Subtitle while cabbie does not have its bus name. */
export const NOT_RUNNING_SUBTITLE = 'Not running';
/** Subtitle while the preference is on and the daemon is off. */
export const PAUSED_SUBTITLE = 'Paused';

/** What the tile needs to know, read from the cabbie controller. */
export interface TileState {
    /** The persisted "Mac keys" preference (`keyboard-enabled`). */
    preference: boolean;
    /** Whether cabbie has its bus name. */
    daemonPresent: boolean;
    /** The model from Status(); null while absent or not yet read. */
    model: MacKeysModel | null;
}

/** The tile's state from a controller (`CabbieController` in the shell). */
export function tileStateOf(controller: {
    readonly enabled: boolean;
    readonly daemonPresent: boolean;
    readonly model: MacKeysModel | null;
}): TileState {
    return {
        preference: controller.enabled,
        daemonPresent: controller.daemonPresent,
        model: controller.model,
    };
}

export interface TileView {
    title: string;
    /** Null hides the subtitle. */
    subtitle: string | null;
    checked: boolean;
    /** What a click (or the toggle keybinding) does; see `toggleView`. */
    action: 'preference' | 'reapply';
    /** Whether the menu arrow is shown; false when there is nothing to list. */
    menuEnabled: boolean;
}

/** A click on a menu item: `SetFeature` or `SetSetting`. */
export type MenuAction =
    | {kind: 'feature'; name: string; on: boolean}
    | {kind: 'setting'; name: string; value: string};

export type MenuEntry =
    | {kind: 'section'; label: string}
    | {kind: 'check'; label: string; checked: boolean; action: MenuAction}
    /** `action` is null for the selected choice: choosing it again does nothing. */
    | {kind: 'radio'; label: string; selected: boolean; action: MenuAction | null};

/**
 * The tile. While cabbie is not on the bus the tile stays clickable and
 * follows the preference, so it can still be turned on or off ahead of the
 * daemon starting; the subtitle says the daemon is not running and the menu
 * is hidden, as there is no Status() to list. While cabbie is present the
 * tile follows `toggleView`: checked from the daemon's own state when it
 * reports one, "Paused" when the preference is on and the daemon is off.
 */
export function tileView(state: TileState): TileView {
    if (!state.daemonPresent) {
        return {
            title: TILE_TITLE,
            subtitle: NOT_RUNNING_SUBTITLE,
            checked: state.preference,
            action: 'preference',
            menuEnabled: false,
        };
    }
    const toggle = toggleView(state.preference, state.model?.enabled ?? null);
    return {
        title: TILE_TITLE,
        subtitle: toggle.label === PAUSED_LABEL ? PAUSED_SUBTITLE : null,
        checked: toggle.checked,
        action: toggle.action,
        menuEnabled: state.model !== null && menuEntries(state.model).length > 0,
    };
}

/**
 * The tile's menu: a "Features" section with a check item per feature flag,
 * then a section per enum setting in `MENU_SETTINGS` with a radio item per
 * choice. Empty when the model has neither.
 */
export function menuEntries(model: MacKeysModel | null): MenuEntry[] {
    if (model === null) return [];
    const entries: MenuEntry[] = [];
    if (model.features.length > 0) {
        entries.push({kind: 'section', label: 'Features'});
        for (const f of model.features) {
            entries.push({
                kind: 'check',
                label: f.label,
                checked: f.on,
                action: {kind: 'feature', name: f.name, on: !f.on},
            });
        }
    }
    for (const group of model.choiceGroups) {
        entries.push({kind: 'section', label: group.label});
        for (const choice of group.choices) {
            const selected = choice.value === group.value;
            entries.push({
                kind: 'radio',
                label: choice.label,
                selected,
                action: selected ? null : {kind: 'setting', name: group.name, value: choice.value},
            });
        }
    }
    return entries;
}
