/**
 * Session-bus transport for cabbie's `com.escapefromny.cabbie1` interface,
 * and a GLib main-loop timer.
 *
 * Imports only Gio and GLib (no GNOME Shell modules), so the D-Bus
 * integration test can run it under plain gjs on a private bus.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import type {CabbieBus} from './controller.js';
import type {Timer} from './debounce.js';

export const BUS_NAME = 'com.escapefromny.cabbie';
export const OBJECT_PATH = '/com/escapefromny/cabbie';
export const IFACE = 'com.escapefromny.cabbie1';

type Log = (message: string) => void;

function call(
    connection: Gio.DBusConnection,
    method: string,
    args: GLib.Variant | null,
    replyType: string | null,
): Promise<GLib.Variant> {
    return new Promise((resolve, reject) => {
        connection.call(
            BUS_NAME,
            OBJECT_PATH,
            IFACE,
            method,
            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            args as any,
            replyType === null ? null : GLib.VariantType.new(replyType),
            Gio.DBusCallFlags.NO_AUTO_START,
            -1,
            null,
            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            (conn: any, result: any) => {
                try {
                    resolve(conn.call_finish(result));
                } catch (e) {
                    reject(e);
                }
            },
        );
    });
}

/** Fire-and-forget calls log their failures; `status()` rejects instead. */
export function createBus(connection: Gio.DBusConnection, log: Log): CabbieBus {
    const send = (method: string, args: GLib.Variant) => {
        call(connection, method, args, '()').catch(e => log(`cabbie ${method} failed: ${e}`));
    };
    return {
        setEnabled: enabled => send('SetEnabled', new GLib.Variant('(b)', [enabled])),
        setFocus: focus => send('SetFocus', new GLib.Variant('(sss)', [...focus])),
        setFeature: (name, on) => send('SetFeature', new GLib.Variant('(sb)', [name, on])),
        setSetting: (name, value) =>
            send(
                'SetSetting',
                new GLib.Variant('(sv)', [name, new GLib.Variant(value.signature, value.value)]),
            ),
        status: () =>
            call(connection, 'Status', null, '(a{sv})').then(
                // eslint-disable-next-line @typescript-eslint/no-explicit-any
                reply => (reply.recursiveUnpack() as any)[0],
            ),
    };
}

/**
 * Watches the daemon's name (NameOwnerChanged underneath). `appeared` runs
 * with the owner's unique name for every new owner, right away if cabbie is
 * already running; `vanished` runs when the owner goes, and once at the
 * start if there is none. Returns the unwatch.
 */
export function watchDaemon(
    connection: Gio.DBusConnection,
    appeared: (owner: string) => void,
    vanished: () => void,
): () => void {
    const id = Gio.bus_watch_name_on_connection(
        connection,
        BUS_NAME,
        Gio.BusNameWatcherFlags.NONE,
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        ((_conn: unknown, _name: string, owner: string) => appeared(owner)) as any,
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        (() => vanished()) as any,
    );
    return () => Gio.bus_unwatch_name(id);
}

/** Subscribes to the daemon's `StatusChanged`; returns the unsubscribe. */
export function onStatusChanged(connection: Gio.DBusConnection, handler: () => void): () => void {
    const id = connection.signal_subscribe(
        BUS_NAME,
        IFACE,
        'StatusChanged',
        OBJECT_PATH,
        null,
        Gio.DBusSignalFlags.NONE,
        () => handler(),
    );
    return () => connection.signal_unsubscribe(id);
}

export const glibTimer: Timer = {
    schedule: (ms, callback) =>
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            callback();
            return GLib.SOURCE_REMOVE;
        }),
    cancel: handle => {
        GLib.source_remove(handle);
    },
};
