// Tests the uninstall reset entry point (build/window-buttons/reset.js) as
// its own gjs process, against a scratch HOME. Runs like
// window-buttons-io.js (see there), with tests/gjs/window-buttons-reset.js.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import System from 'system';

import {
    apply, cleanUp, CONFIG, CSS3, CSS4, EXT, fresh, L, OVERRIDES, PATH, STATE_FILE, withFlatpak,
} from './window-buttons-env.js';
import {check, exists, finish, link, list, put, rmTree, text} from './window-buttons-harness.js';

// -- The reset entry point ----------------------------------------------------

function runReset() {
    GLib.setenv('PATH', PATH, true);
    const gjs = GLib.find_program_in_path('gjs');
    const proc = Gio.Subprocess.new([gjs, '-m', `${GLib.get_current_dir()}/build/window-buttons/reset.js`],
        Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_PIPE);
    const [, , stderr] = proc.communicate_utf8(null, null);
    return {status: proc.get_exit_status(), stderr};
}

{
    const io = fresh();
    withFlatpak(true);
    put(CSS4, 'a {}\n');
    apply(io, EXT);
    const r = runReset();
    check(r.status === 0, `reset: exits 0 (${r.stderr.trim()})`);
    check(text(CSS4) === 'a {}\n' && !exists(CSS3), 'reset: import lines and the gtk.css we created are gone');
    check(!exists(`${CONFIG}/gtk-4.0/escapefromny`) && !exists(OVERRIDES), 'reset: our files and overrides are gone');
    check(!exists(STATE_FILE), 'reset: state is gone');

    const again = runReset();
    check(again.status === 0 && text(CSS4) === 'a {}\n', 'reset with no state: exits 0, changes nothing');
}

{
    const io = fresh();
    put(CSS3, 'a {}\n');
    apply(io, EXT);
    GLib.chmod(CSS3, 0o444);
    const r = runReset();
    check(r.status === 1 && r.stderr.includes('gtk-3.0') && r.stderr.includes('read-only'),
        'reset: a failed step (a read-only gtk.css) exits 1 and says why');
    check(!exists(`${CONFIG}/gtk-4.0`) && exists(STATE_FILE) && text(CSS3) === `${L}\na {}\n`,
        'reset: the rest is removed; that gtk.css and the record are kept for a rerun');
    GLib.chmod(CSS3, 0o644);
    const rerun = runReset();
    check(rerun.status === 0 && !exists(STATE_FILE) && text(CSS3) === 'a {}\n', 'reset: a rerun after fixing it finishes');
}

{
    const io = fresh();
    apply(io, EXT);
    rmTree(CSS3);
    link(CSS3, '/nonexistent-efny/gtk.css');
    const r = runReset();
    check(r.status === 0 && r.stderr.includes('no import line to remove'),
        'reset: a dangling gtk.css link is noted, not an error');
    check(!exists(`${CONFIG}/gtk-3.0/escapefromny`) && !exists(`${CONFIG}/gtk-4.0`) && !exists(STATE_FILE),
        'reset: with a dangling gtk.css link, everything of ours is removed');
}

{
    const io = fresh();
    withFlatpak(true);
    apply(io, EXT);
    rmTree(OVERRIDES);
    link(OVERRIDES, '/nonexistent-efny/global');
    const r = runReset();
    check(r.status === 0 && r.stderr.includes('no entries of ours to remove there'),
        'reset: a dangling overrides link is noted, not an error');
    check(!exists(STATE_FILE) && !exists(`${CONFIG}/gtk-4.0`) && GLib.file_test(OVERRIDES, GLib.FileTest.IS_SYMLINK),
        'reset: with a dangling overrides link, the rest is removed, the record cleared and the link left');
}

{
    const io = fresh();
    apply(io, EXT);
    put(STATE_FILE, '{corrupt');
    const r = runReset();
    check(r.status === 0, 'reset with a corrupt state: exits 0');
    check(text(CSS3) === '' && !exists(`${CONFIG}/gtk-3.0/escapefromny`), 'reset with a corrupt state: lines and files gone');
    check(!exists(STATE_FILE) && text(`${STATE_FILE}.corrupt`) === '{corrupt',
        'reset with a corrupt state: the state is moved aside to .corrupt');
    const again = runReset();
    check(again.status === 0 && !again.stderr.includes('unreadable'), 'reset after that: no state, nothing to say');
}

{
    let shellImports = false;
    for (const name of list('build/window-buttons')) {
        if (name.endsWith('.js') && text(`build/window-buttons/${name}`).includes('resource:///')) shellImports = true;
    }
    check(!shellImports, 'nothing under build/window-buttons imports GNOME Shell resources');
}

cleanUp();
if (finish() > 0) System.exit(1);
