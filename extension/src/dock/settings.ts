/**
 * The dock's settings keys, read into checked values.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

import {STACK_KEYS} from './stacks/keys.js';
import {
    GRID_OPACITY_DEFAULT, ICON_SIZE_DEFAULT, ICON_SIZE_MAX, ICON_SIZE_MIN, MAGNIFICATION_DEFAULT, MAGNIFICATION_MAX, MAGNIFICATION_MIN,
    MAGNIFICATION_OFF, OPACITY_DEFAULT, OPACITY_MAX,
} from './tuning.js';

export const ENABLED_KEY = 'dock-enabled';
export const ICON_SIZE_KEY = 'dock-icon-size';
export const SHOW_INDICATORS_KEY = 'dock-show-indicators';
export const MAGNIFICATION_KEY = 'dock-magnification';
export const ANIMATE_OPENING_KEY = 'dock-animate-opening';
export const OPACITY_KEY = 'dock-opacity';
export const GRID_OPACITY_KEY = 'dock-grid-opacity';
export const SHOW_RECENT_KEY = 'dock-show-recent';
export const SHOW_APPS_BUTTON_KEY = 'dock-show-apps-button';
/** Internal: the recent apps list, newest first (`recent.ts`). */
export const RECENT_APPS_KEY = 'dock-recent-apps';
/** Internal: the other docks this dock turned off (`coexist-model.ts`). */
export const REPLACED_DOCKS_KEY = 'dock-replaced-docks';
/** Hidden: app ids (and `show-apps`, `trash`) whose icons are drawn as they come. */
export const ICON_NORMALIZE_SKIP_KEY = 'dock-icon-normalize-skip';

/** Keys the dock program follows itself (`config`). */
export const CONFIG_KEYS = [
    ICON_SIZE_KEY, MAGNIFICATION_KEY, SHOW_INDICATORS_KEY, ANIMATE_OPENING_KEY, OPACITY_KEY, GRID_OPACITY_KEY,
] as const;
/** Keys that change which items the dock shows. */
export const ITEM_KEYS = [SHOW_RECENT_KEY, RECENT_APPS_KEY, SHOW_APPS_BUTTON_KEY, ...STACK_KEYS] as const;
/** Keys that change how icons are normalized. */
export const ICON_KEYS = [ICON_NORMALIZE_SKIP_KEY] as const;

export interface DockConfig {
    /** Resting icon size, logical pixels. */
    iconSize: number;
    showIndicators: boolean;
    /** Magnified icon size, logical pixels; 0 is Off. */
    magnification: number;
    animateOpening: boolean;
    /** Of the background, in percent. */
    opacity: number;
    /** Of a stack's that opens as a grid. */
    gridOpacity: number;
    /** The Show Apps tile leads the items (`buildItems`). */
    showAppsButton: boolean;
}

export interface SettingsReader {
    get_boolean(key: string): boolean;
    get_int(key: string): number;
}

/** Resting icon size, rounded and clamped to the slider's range. */
export function clampIconSize(value: number): number {
    if (!Number.isFinite(value)) return ICON_SIZE_DEFAULT;
    return Math.min(ICON_SIZE_MAX, Math.max(ICON_SIZE_MIN, Math.round(value)));
}

/**
 * 0 (or less) is Off; anything else is a magnified size in the slider's
 * range. The schema cannot exclude 1-15, so those read as the minimum.
 */
export function clampMagnification(value: number): number {
    if (!Number.isFinite(value)) return MAGNIFICATION_DEFAULT;
    const v = Math.round(value);
    if (v <= MAGNIFICATION_OFF) return MAGNIFICATION_OFF;
    return Math.min(MAGNIFICATION_MAX, Math.max(MAGNIFICATION_MIN, v));
}

/** A background's opacity in whole percent. */
export function clampOpacity(value: number, otherwise: number = OPACITY_DEFAULT): number {
    if (!Number.isFinite(value)) return otherwise;
    return Math.min(OPACITY_MAX, Math.max(0, Math.round(value)));
}

export function readConfig(settings: SettingsReader): DockConfig {
    return {
        iconSize: clampIconSize(settings.get_int(ICON_SIZE_KEY)),
        showIndicators: settings.get_boolean(SHOW_INDICATORS_KEY),
        magnification: clampMagnification(settings.get_int(MAGNIFICATION_KEY)),
        animateOpening: settings.get_boolean(ANIMATE_OPENING_KEY),
        opacity: clampOpacity(settings.get_int(OPACITY_KEY)),
        gridOpacity: clampOpacity(settings.get_int(GRID_OPACITY_KEY), GRID_OPACITY_DEFAULT),
        showAppsButton: settings.get_boolean(SHOW_APPS_BUTTON_KEY),
    };
}
