// Test-only probe for crates/gtk4-menus/tests/nested.rs, loaded only into
// the nested headless shell (by a read-only symlink from its scratch data
// dir). It exports, on the shell's own connection to the nested session
// bus, what Mutter knows about every window: the D-Bus properties GTK
// announced at realize (gtk_menubar_object_path above all) and its size.
//
//   gdbus call -d org.gnome.Shell -o /com/escapefromny/Gtk4MenusProbe \
//       -m com.escapefromny.Gtk4MenusProbe.Windows
//
// gives one string per window: pid|menubar path|application id|width|height|title.
import Gio from 'gi://Gio';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const XML = `<node>
  <interface name="com.escapefromny.Gtk4MenusProbe">
    <method name="Windows"><arg type="as" direction="out"/></method>
  </interface>
</node>`;

export default class Probe extends Extension {
    enable() {
        this._dbus = Gio.DBusExportedObject.wrapJSObject(XML, this);
        this._dbus.export(Gio.DBus.session, '/com/escapefromny/Gtk4MenusProbe');
    }

    disable() {
        this._dbus?.unexport();
        this._dbus = null;
    }

    Windows() {
        return global.get_window_actors().map(a => {
            const w = a.get_meta_window();
            const r = w.get_frame_rect();
            return [w.get_pid(), w.get_gtk_menubar_object_path() ?? '', w.get_gtk_application_id() ?? '',
                r.width, r.height, w.get_title() ?? ''].join('|');
        });
    }
}
