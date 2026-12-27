/**
 * Headless Shell <-> snake bridge.
 *
 * Watches GNOME Shell window focus and reports FocusChanged over D-Bus to
 * `com.escapefromny.snake` (which `efny-menubar` monitors), refreshes on
 * snake's `MenusChanged` signal, and registers the Quit / Hide / Hide
 * Others command keybindings. Draws nothing in GNOME's panel.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {glibTimer} from '../cabbie/dbus.js';
import * as CommandBindings from './command-bindings.js';
import {DAEMON_BUS, DAEMON_IFACE, DAEMON_PATH, daemonCall} from './daemon.js';
import {FocusBridge, type FocusSnapshot} from './focus.js';

let bridge: FocusBridge | null = null;
let focusConnection: number | null = null;
let menusChangedSubId: number | null = null;

function readFocusedWindow(): FocusSnapshot | null {
    const win = global.display.focus_window;
    if (!win) return null;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const w = win as any;
    let windowId = 0;
    let pid = 0;
    try {
        windowId = w.get_id() ?? 0;
        pid = w.get_pid() ?? 0;
    } catch (_) { /* ignore */ }
    return {
        appId: w.gtk_application_id ?? w.wm_class ?? '?',
        title: w.title ?? '?',
        windowId,
        pid,
        busName: w.gtk_unique_bus_name ?? '',
        menubarPath: w.gtk_menubar_object_path ?? '',
        appMenuPath: w.gtk_app_menu_object_path ?? '',
        appActionsPath: w.gtk_application_object_path ?? '',
        winActionsPath: w.gtk_window_object_path ?? '',
        wmClass: w.wm_class ?? '',
    };
}

async function sendFocusChanged(win: FocusSnapshot): Promise<string> {
    const reply = await daemonCall(
        'FocusChanged',
        new GLib.Variant('(ssuusssss)', [
            win.appId, win.title, win.windowId, win.pid,
            win.busName, win.menubarPath, win.appMenuPath,
            win.appActionsPath, win.winActionsPath,
        ]),
        GLib.VariantType.new('(s)'),
    );
    return reply.get_child_value(0).get_string()[0] ?? '';
}

export function enable(settings: Gio.Settings): void {
    disable();
    log('[escapefromny] Snake bridge enabled');

    CommandBindings.enable(settings);

    const next = new FocusBridge({
        timer: glibTimer,
        currentWindow: readFocusedWindow,
        sendFocus: sendFocusChanged,
        log: message => log(`[escapefromny] ${message}`),
    });
    bridge = next;

    focusConnection = global.display.connect(
        'notify::focus-window',
        () => next.onFocusChanged(),
    );

    menusChangedSubId = Gio.DBus.session.signal_subscribe(
        DAEMON_BUS,
        DAEMON_IFACE,
        'MenusChanged',
        DAEMON_PATH,
        null,
        Gio.DBusSignalFlags.NONE,
        () => next.menusChanged(),
    );

    next.start();
}

/** Tells snake of the focused window again, for a bar that has only just begun to listen. */
export function refocus(): void {
    bridge?.refocus();
}

export function disable(): void {
    const active = bridge !== null || focusConnection !== null || menusChangedSubId !== null;

    CommandBindings.disable();

    bridge?.stop();
    bridge = null;

    if (menusChangedSubId !== null) {
        Gio.DBus.session.signal_unsubscribe(menusChangedSubId);
        menusChangedSubId = null;
    }

    if (focusConnection !== null) {
        global.display.disconnect(focusConnection);
        focusConnection = null;
    }

    if (active) log('[escapefromny] Snake bridge disabled');
}
