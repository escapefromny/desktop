// A fake cabbie service for the D-Bus integration test: the interface from
// the M5/M7 D-Bus contract, recording every call with its GVariant type.
// Options add C1: `displayChords` (the method; absent, a call is
// UnknownMethod), `chords` (accelerator → chord answered), `delayMs` (how
// long DisplayChords takes) and `generation` (Status's keymap_generation,
// absent when null).

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {BUS_NAME, OBJECT_PATH, IFACE} from '../../build/cabbie/dbus.js';

const CHORDS_XML = `
  <method name="DisplayChords"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="as" direction="out"/></method>`;

const xml = displayChords => `<node><interface name="${IFACE}">${displayChords ? CHORDS_XML : ''}
  <method name="SetFocus"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/></method>
  <method name="SetScreenFocus"><arg type="b" direction="in"/></method>
  <method name="SetEnabled"><arg type="b" direction="in"/></method>
  <method name="SetFeature"><arg type="s" direction="in"/><arg type="b" direction="in"/></method>
  <method name="SetSetting"><arg type="s" direction="in"/><arg type="v" direction="in"/></method>
  <method name="Status"><arg type="a{sv}" direction="out"/></method>
  <signal name="StatusChanged"/>
</interface></node>`;

export const ERR = 'com.escapefromny.cabbie1.Error';

function statusVariant(state) {
    const generation = state.generation === null
        ? {}
        : {keymap_generation: new GLib.Variant('t', state.generation)};
    return new GLib.Variant('(a{sv})', [{
        ...generation,
        version: new GLib.Variant('s', '0.1.0'),
        enabled: new GLib.Variant('b', state.enabled),
        features: new GLib.Variant('a{sb}', state.features),
        settings: new GLib.Variant('a{sv}', Object.fromEntries(Object.entries(state.settings)
            .map(([k, v]) => [k, new GLib.Variant(typeof v === 'boolean' ? 'b' : 's', v)]))),
        setting_choices: new GLib.Variant('a{sas}', state.choices),
        focus: new GLib.Variant('(sss)', state.focus),
    }]);
}

/** A cabbie stand-in on its own bus connection; close() drops its name. */
export async function startService({displayChords = false, chords = {}, delayMs = 0, generation = null} = {}) {
    const address = Gio.dbus_address_get_for_bus_sync(Gio.BusType.SESSION, null);
    const conn = Gio.DBusConnection.new_for_address_sync(address,
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
        null, null);
    const service = {
        conn,
        calls: [],
        state: {
            enabled: true,
            features: {terminal_ergo: true, macos_globals: true},
            settings: {capslock_mode: 'caps', option_chars: 'us', multi_lang: false},
            choices: {capslock_mode: ['caps', 'cmd'], option_chars: ['off', 'us', 'abc']},
            focus: ['', '', ''],
            generation,
            chords,
            delayMs,
        },
        changed() {
            exported.emit_signal('StatusChanged', null);
        },
        close() {
            exported.unexport();
            conn.close_sync(null);
        },
    };
    const reply = (inv, fn) => {
        const err = fn();
        if (err) inv.return_dbus_error(`${ERR}.${err}`, err);
        else inv.return_value(null);
    };
    const exported = Gio.DBusExportedObject.wrapJSObject(xml(displayChords), {
        DisplayChordsAsync([app, wm, accels], inv) {
            const type = inv.get_parameters().get_type_string();
            service.calls.push(['DisplayChords', type, app, wm, accels]);
            const answer = () => inv.return_value(new GLib.Variant('(as)',
                [accels.map(a => service.state.chords[a] ?? '')]));
            if (service.state.delayMs === 0) answer();
            else GLib.timeout_add(GLib.PRIORITY_DEFAULT, service.state.delayMs, () => {
                answer();
                return GLib.SOURCE_REMOVE;
            });
        },
        SetFocusAsync([a, w, t], inv) {
            reply(inv, () => {
                service.calls.push(['SetFocus', a, w, t]);
                service.state.focus = [a, w, t];
            });
        },
        SetEnabledAsync([on], inv) {
            reply(inv, () => {
                service.calls.push(['SetEnabled', on]);
                service.state.enabled = on;
            });
        },
        SetFeatureAsync([name, on], inv) {
            reply(inv, () => {
                service.calls.push(['SetFeature', name, on]);
                if (!(name in service.state.features)) return 'UnknownFeature';
                service.state.features[name] = on;
                service.changed();
            });
        },
        SetSettingAsync([name, value], inv) {
            reply(inv, () => {
                const type = value instanceof GLib.Variant ? value.get_type_string() : typeof value;
                service.calls.push(['SetSetting', name, type, value.unpack()]);
                if (!(name in service.state.settings)) return 'UnknownSetting';
                const want = typeof service.state.settings[name] === 'boolean' ? 'b' : 's';
                if (type !== want) return 'InvalidValue';
                service.state.settings[name] = value.unpack();
                service.changed();
            });
        },
        StatusAsync(_args, inv) {
            service.calls.push(['Status']);
            inv.return_value(statusVariant(service.state));
        },
    });
    exported.export(conn, OBJECT_PATH);
    const [code] = conn.call_sync('org.freedesktop.DBus', '/org/freedesktop/DBus',
        'org.freedesktop.DBus', 'RequestName', new GLib.Variant('(su)', [BUS_NAME, 4]),
        GLib.VariantType.new('(u)'), Gio.DBusCallFlags.NONE, -1, null).deepUnpack();
    if (code !== 1) throw new Error(`RequestName returned ${code}`);
    return service;
}
