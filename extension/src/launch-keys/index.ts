/**
 * The Mission Control and Launchpad keys, the shell side (DK-65). The
 * decisions are in `model.ts`.
 *
 * Bound with `Main.wm.addKeybinding` in the normal and overview action
 * modes while `keys-enabled` is on, whether the system menu is on or off.
 * Shell objects touched: `Main.wm.addKeybinding`/`removeKeybinding`;
 * `Main.overview`'s public `isDummy`, `visibleTarget`,
 * `animationInProgress`, `toggle()`, `showApps()`, `hide()` and its
 * `hidden` signal (only while the app grid waits for a close to end);
 * `Main.overview.dash.showAppsButton.checked`, read for the page and set to
 * switch the window picker to the app grid, as GNOME's own
 * toggle-application-view key and the dock's Show Apps tile (DK-25) do.
 */

import type Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {AppGridAfterClose} from '../dock/overview-model.js';
import {KEYS_ENABLED_KEY, keyStep, LaunchKeys, overviewPageOf, type KeyStep, type OverviewFacts} from './model.js';

interface OverviewLike {
    isDummy: boolean;
    visibleTarget: boolean;
    animationInProgress: boolean;
    dash: {showAppsButton: {checked: boolean}};
}

const overview = () => Main.overview as unknown as OverviewLike;

function facts(): OverviewFacts {
    const o = overview();
    // A dummy overview has no dash (its `dash` getter throws).
    if (o.isDummy) return {isDummy: true, visibleTarget: false, animationInProgress: false, appsChecked: false};
    return {
        isDummy: false,
        visibleTarget: o.visibleTarget,
        animationInProgress: o.animationInProgress,
        appsChecked: o.dash.showAppsButton.checked,
    };
}

const say = (message: string) => log(`[escapefromny] launch keys: ${message}`);

/** The app grid waiting for a close of the overview to end; dropped when the keys go. */
let afterClose: AppGridAfterClose | null = null;

function appGridAfterClose(): AppGridAfterClose {
    afterClose ??= new AppGridAfterClose({
        onHidden: handler => {
            const id = Main.overview.connect('hidden', () => handler());
            return () => Main.overview.disconnect(id);
        },
        later: run => {
            const id = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
                try {
                    run();
                } catch (e) {
                    say(`opening the app grid failed: ${e}`);
                }
                return GLib.SOURCE_REMOVE;
            });
            return () => GLib.Source.remove(id);
        },
        page: () => overviewPageOf(facts()),
        showApps: () => Main.overview.showApps(),
    });
    return afterClose;
}

function run(step: KeyStep): void {
    switch (step.kind) {
    case 'toggle': Main.overview.toggle(); break;
    case 'show': Main.overview.show(); break;
    case 'show-apps': Main.overview.showApps(); break;
    case 'show-apps-after-close': appGridAfterClose().request(); break;
    case 'hide': Main.overview.hide(); break;
    case 'apps-button': if (!overview().isDummy) overview().dash.showAppsButton.checked = step.checked; break;
    case 'none': break;
    }
}

let keys: LaunchKeys | null = null;

/** Binds the keys while `keys-enabled` is on and follows it. */
export function enable(settings: Gio.Settings): void {
    if (keys) return;
    keys = new LaunchKeys({
        enabled: () => settings.get_boolean(KEYS_ENABLED_KEY),
        onEnabledChanged: handler => {
            const id = settings.connect(`changed::${KEYS_ENABLED_KEY}`, () => handler());
            return () => settings.disconnect(id);
        },
        addKeybinding: (name, handler) => Main.wm.addKeybinding(
            name,
            settings,
            Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW,
            () => handler(),
        ) !== Meta.KeyBindingAction.NONE,
        removeKeybinding: name => Main.wm.removeKeybinding(name),
        press: key => run(keyStep(key, facts())),
        cancelPending: () => {
            afterClose?.cancel();
            afterClose = null;
        },
        log: say,
    });
    keys.start();
}

/** Removes the keys and stops following the setting. */
export function disable(): void {
    keys?.stop();
    keys = null;
}
