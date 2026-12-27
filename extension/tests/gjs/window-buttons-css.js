// Parses the shipped window-button stylesheets (build/window-buttons/gtk-N.0/
// window-buttons.css) with a GTK 3 and a GTK 4 CssProvider and fails on any
// parsing error or warning.
//
// CSS parsing needs no display, and this test refuses to run with one in
// the environment. GTK 3 and GTK 4 cannot share a process, so the parent
// runs this file once per toolkit. From a directory holding build/ and
// tests/gjs/:
//
//     env -i PATH=/usr/bin:/bin LANG=C.UTF-8 HOME=<scratch>/home \
//         XDG_CONFIG_HOME=<scratch>/cfg XDG_DATA_HOME=<scratch>/data \
//         XDG_STATE_HOME=<scratch>/state XDG_CACHE_HOME=<scratch>/cache \
//         XDG_RUNTIME_DIR=<scratch>/run GSETTINGS_BACKEND=memory \
//         timeout -k 5 60 gjs -m tests/gjs/window-buttons-css.js

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import System from 'system';

for (const name of ['DISPLAY', 'WAYLAND_DISPLAY', 'DBUS_SESSION_BUS_ADDRESS', 'AT_SPI_BUS_ADDRESS']) {
    if (GLib.getenv(name)) {
        printerr(`refusing to run: ${name} is set (run scrubbed, with no display or bus)`);
        System.exit(2);
    }
}

const here = GLib.path_get_dirname(GLib.filename_from_uri(import.meta.url)[0]);
const root = GLib.canonicalize_filename(`${here}/../../build/window-buttons`, null);
const toolkit = ARGV[0];

if (toolkit === undefined) {
    // Parent: run each toolkit in its own process; any stray GTK message fails.
    let failed = false;
    for (const tk of ['3', '4']) {
        const proc = Gio.Subprocess.new(['gjs', '-m', `${here}/window-buttons-css.js`, tk],
            Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_MERGE);
        const [, out] = proc.communicate_utf8(null, null);
        print(out.trimEnd());
        const noise = out.split('\n').filter(l => /WARNING|CRITICAL|Gtk-Message|error/i.test(l) && !l.startsWith('ok '));
        if (!proc.get_successful() || noise.length > 0) {
            failed = true;
            const how = proc.get_if_exited() ? `exit ${proc.get_exit_status()}` : 'killed by a signal';
            print(`not ok - GTK ${tk}: ${how}, ${noise.length} stray message(s)`);
        }
    }
    print(failed ? 'FAILED' : 'PASSED');
    System.exit(failed ? 1 : 0);
}

const {default: Gtk} = await import(`gi://Gtk?version=${toolkit}.0`);
const path = `${root}/gtk-${toolkit}.0/window-buttons.css`;
const source = new TextDecoder().decode(GLib.file_get_contents(path)[1]);
// Loading a url() image needs a display (GTK 3 crashes without one), so
// each url() is parsed as `none`. That the files exist next to the
// stylesheet is checked by the node tests; the renders check they draw.
const urls = [...source.matchAll(/url\("[^"]*"\)/g)].length;
const css = source.replace(/url\("[^"]*"\)/g, 'none');

const problems = [];
const provider = new Gtk.CssProvider();
provider.connect('parsing-error', (_p, section, error) => {
    const where = section.to_string ? section.to_string() : `line ${section.get_start_line() + 1}`;
    problems.push(`${where}: ${error.message}`);
});
try {
    if (toolkit === '3') provider.load_from_data(css);
    else provider.load_from_string(css);
} catch (e) {
    problems.push(`loading threw: ${e.message}`);
}
if (provider.to_string().trim().length === 0) problems.push('nothing parsed');

for (const p of problems) print(`not ok - GTK ${toolkit}: ${p}`);
if (problems.length === 0) print(`ok - GTK ${toolkit}: ${path} parses cleanly (${urls} url()s parsed as none)`);
System.exit(problems.length === 0 ? 0 : 1);
