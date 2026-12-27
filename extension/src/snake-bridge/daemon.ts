import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export const DAEMON_BUS = 'com.escapefromny.snake';
export const DAEMON_PATH = '/com/escapefromny/snake';
export const DAEMON_IFACE = 'com.escapefromny.snake';

export function daemonCall(
    method: string,
    args: GLib.Variant,
    replyType: GLib.VariantType | null,
): Promise<GLib.Variant> {
    return new Promise((resolve, reject) => {
        Gio.DBus.session.call(
            DAEMON_BUS,
            DAEMON_PATH,
            DAEMON_IFACE,
            method,
            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            args as any,
            replyType,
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
