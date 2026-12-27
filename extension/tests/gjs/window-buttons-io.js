// Tests the window buttons' Gio layer (build/window-buttons/gio-io.js) and
// apply/remove through it, against a scratch HOME.
//
// It writes gtk.css files, Flatpak overrides, a state file and the
// button-layout setting, so it refuses to run unless every one of those
// lives in scratch: HOME and all XDG_* dirs set and outside /home, and
// GSETTINGS_BACKEND=memory (see window-buttons-env.js).
// `just test-window-buttons` sets that up; by hand, from a directory
// holding build/ and tests/gjs/:
//
//     s=$(mktemp -d)
//     env -i PATH=/usr/bin:/bin LANG=C.UTF-8 HOME=$s/home \
//         XDG_CONFIG_HOME=$s/cfg XDG_DATA_HOME=$s/data XDG_STATE_HOME=$s/state \
//         XDG_CACHE_HOME=$s/cache XDG_RUNTIME_DIR=$s/run GSETTINGS_BACKEND=memory \
//         timeout -k 5 60 gjs -m tests/gjs/window-buttons-io.js

import GLib from 'gi://GLib';
import System from 'system';

import {
    apply, cleanUp, CONFIG, CSS3, CSS4, DATA, DEFAULT, EXT, fresh, L, LAYOUT_KEY, logs, OUR_LAYOUT, OVERRIDES, remove,
    SHIPPED_FILES, STATE, STATE_FILE, TOOLKITS, withFlatpak, WORK, wm,
} from './window-buttons-env.js';
import {
    bytes, check, exists, finish, isLink, link, list, modeOf, put, text, throws,
} from './window-buttons-harness.js';

// -- The Gio layer -----------------------------------------------------------

{
    const io = fresh();
    check(io.configDir === CONFIG && io.dataDir === DATA && io.stateDir === STATE, 'paths come from the XDG dirs');

    put(`${WORK}/dots/a`, 'x');
    link(`${WORK}/dots/l`, 'a');
    check(io.lstat(`${WORK}/dots/a`).kind === 'file', 'lstat: file');
    check(io.lstat(`${WORK}/dots`).kind === 'dir', 'lstat: dir');
    check(io.lstat(`${WORK}/dots/nope`).kind === 'missing', 'lstat: missing');
    check(io.lstat(`${WORK}/dots/a/below`).kind === 'missing', 'lstat: below a file is missing');
    const l = io.lstat(`${WORK}/dots/l`);
    check(l.kind === 'symlink' && l.target === 'a', 'lstat: symlink and its stored target');

    check(io.readText(`${WORK}/dots/nope`) === null, 'readText: missing is null');
    put(`${WORK}/dots/bom`, new Uint8Array([0xEF, 0xBB, 0xBF, 0x61, 0x0D, 0x0A]));
    check(io.readText(`${WORK}/dots/bom`) === '﻿a\r\n', 'readText keeps a BOM and CRLF');
    put(`${WORK}/dots/bad`, new Uint8Array([0x61, 0xFF]));
    check(throws(() => io.readText(`${WORK}/dots/bad`)), 'readText refuses invalid UTF-8');

    io.writeText(`${WORK}/dots/bom2`, '﻿a\r\n');
    check(JSON.stringify([...bytes(`${WORK}/dots/bom2`)]) === JSON.stringify([0xEF, 0xBB, 0xBF, 0x61, 0x0D, 0x0A]),
        'writeText writes a BOM and CRLF back as bytes');
    put(`${WORK}/dots/m`, 'old', 0o600);
    io.writeText(`${WORK}/dots/m`, 'new');
    check(text(`${WORK}/dots/m`) === 'new' && modeOf(`${WORK}/dots/m`) === 0o600, 'writeText keeps mode 0600');
    put(`${WORK}/dots/m2`, 'old', 0o640);
    io.writeText(`${WORK}/dots/m2`, 'new');
    check(modeOf(`${WORK}/dots/m2`) === 0o640, 'writeText keeps mode 0640');
    // The umask (022 or 002) would take write bits from a new file; an existing file keeps them.
    put(`${WORK}/dots/m3`, 'old', 0o666);
    io.writeText(`${WORK}/dots/m3`, 'new');
    check(text(`${WORK}/dots/m3`) === 'new' && modeOf(`${WORK}/dots/m3`) === 0o666, 'writeText keeps mode 0666 past the umask');
    io.writeText(`${WORK}/dots/new`, 'n');
    check(text(`${WORK}/dots/new`) === 'n' && (modeOf(`${WORK}/dots/new`) & 0o600) === 0o600, 'writeText creates a new file');
    check(io.lstat(`${WORK}/dots/m`).mode === 0o600 && io.lstat(`${WORK}/dots/m3`).mode === 0o666,
        'lstat gives a file\'s permission bits');
    check(io.lstat(`${WORK}/dots/l`).mode === undefined, 'lstat gives no mode for a link');
    check(throws(() => io.writeText(`${WORK}/dots/l`, 'x')) && isLink(`${WORK}/dots/l`) && text(`${WORK}/dots/a`) === 'x',
        'writeText refuses to replace a symlink');
    GLib.mkdir_with_parents(`${WORK}/dots/adir`, 0o755);
    check(throws(() => io.writeText(`${WORK}/dots/adir`, 'x')), 'writeText over a directory fails');
    const names = ['a', 'adir', 'bad', 'bom', 'bom2', 'l', 'm', 'm2', 'm3', 'new'];
    check(JSON.stringify(list(`${WORK}/dots`)) === JSON.stringify(names), 'no temp files are left behind');

    put(`${WORK}/dots/mv-a`, 'A');
    put(`${WORK}/dots/mv-b`, 'B');
    io.moveFile(`${WORK}/dots/mv-a`, `${WORK}/dots/mv-b`);
    check(!exists(`${WORK}/dots/mv-a`) && text(`${WORK}/dots/mv-b`) === 'A', 'moveFile renames over an existing file');
    check(throws(() => io.moveFile(`${WORK}/dots/mv-a`, `${WORK}/dots/mv-c`)), 'moveFile of a missing file fails');

    io.makeDir(`${WORK}/dots/x/y/z`);
    io.makeDir(`${WORK}/dots/x/y/z`);
    check(io.lstat(`${WORK}/dots/x/y/z`).kind === 'dir', 'makeDir makes parents and accepts an existing dir');
    put(`${WORK}/dots/x/y/z/f`, 'x');
    check(throws(() => io.deleteFile(`${WORK}/dots/x/y/z`)), 'deleteFile refuses a non-empty dir');
    check(JSON.stringify(io.listDir(`${WORK}/dots/x/y/z`)) === '["f"]', 'listDir');
    io.copyFile(`${WORK}/dots/a`, `${WORK}/dots/x/y/z/f`);
    check(text(`${WORK}/dots/x/y/z/f`) === 'x', 'copyFile overwrites');
    io.deleteFile(`${WORK}/dots/l`);
    check(!exists(`${WORK}/dots/l`) && exists(`${WORK}/dots/a`), 'deleteFile on a link deletes the link only');

    check(io.getLayout() === DEFAULT, 'getLayout reads the memory backend');
    io.setLayout('close:');
    check(wm.get_string(LAYOUT_KEY) === 'close:', 'setLayout writes it');

    withFlatpak(false);
    check(io.hasFlatpak() === (GLib.find_program_in_path('flatpak') !== null), 'hasFlatpak follows PATH');
    withFlatpak(true);
    check(io.hasFlatpak() === true, 'hasFlatpak finds flatpak on PATH');
}

// -- Apply and remove through Gio --------------------------------------------

{
    const io = fresh();
    withFlatpak(true);
    put(CSS4, '﻿window { color: red; }\r\n/* end */', 0o600);
    const before = text(CSS4);
    const r = apply(io, EXT);
    check(r.errors.length === 0, 'apply: no errors');
    check(text(CSS3) === `${L}\n`, 'apply: creates gtk-3.0/gtk.css with the line');
    check(text(CSS4) === `﻿${L}\r\nwindow { color: red; }\r\n/* end */`, 'apply: line first after the BOM, CRLF kept');
    check(modeOf(CSS4) === 0o600, 'apply: gtk.css mode kept');
    for (const t of TOOLKITS) {
        check(JSON.stringify(list(`${CONFIG}/${t}/escapefromny`)) === JSON.stringify([...SHIPPED_FILES[t]].sort()),
            `apply: ${t} shipped files installed`);
    }
    check(text(OVERRIDES) === '[Context]\nfilesystems=xdg-config/gtk-3.0:ro;xdg-config/gtk-4.0:ro;\n', 'apply: overrides written');
    check(wm.get_string(LAYOUT_KEY) === OUR_LAYOUT, 'apply: layout set');
    const state = JSON.parse(text(STATE_FILE));
    check(state.version === 1 && state.layout.saved === DEFAULT && state.toolkits['gtk-3.0'].createdCss === true,
        'apply: state recorded');

    wm.set_string(LAYOUT_KEY, ':close');
    check(apply(io, EXT).errors.length === 0 && wm.get_string(LAYOUT_KEY) === ':close', 'reconcile leaves the user\'s layout');
    wm.set_string(LAYOUT_KEY, OUR_LAYOUT);

    const r2 = remove(io);
    check(r2.errors.length === 0, 'remove: no errors');
    check(text(CSS4) === before && modeOf(CSS4) === 0o600, 'remove: user gtk.css back byte for byte, mode kept');
    check(!exists(`${CONFIG}/gtk-3.0`), 'remove: the gtk-3.0 dir we created is gone');
    check(!exists(`${CONFIG}/gtk-4.0/escapefromny`), 'remove: our gtk-4.0 files are gone');
    check(!exists(OVERRIDES) && !exists(`${DATA}/flatpak`), 'remove: the overrides file and the dirs we created for it are gone');
    check(!exists(STATE_FILE) && !exists(`${STATE}/escapefromny`), 'remove: state and its dir are gone');
    check(wm.get_string(LAYOUT_KEY) === DEFAULT, 'remove: layout restored');
}

{
    const io = fresh();
    withFlatpak(false);
    // gtk-4.0 -> dots/gtk4 (dir link); gtk.css -> ../shared/a.css -> /abs/b.css (chain, relative then absolute).
    GLib.mkdir_with_parents(`${WORK}/dots/gtk4`, 0o755);
    link(`${CONFIG}/gtk-4.0`, `${WORK}/dots/gtk4`);
    link(`${WORK}/dots/gtk4/gtk.css`, '../shared/a.css');
    link(`${WORK}/dots/shared/a.css`, `${WORK}/dots/real/b.css`);
    put(`${WORK}/dots/real/b.css`, 'a {}', 0o640);
    link(CSS3, '/nonexistent-efny/gtk.css');
    const r = apply(io, EXT);
    check(r.errors.length === 1 && /gtk-3\.0/.test(r.errors[0]), 'dangling gtk-3.0 link: one error, for gtk-3.0');
    check(isLink(CSS3) && !exists(`${CONFIG}/gtk-3.0/escapefromny`), 'dangling gtk-3.0 link: toolkit skipped');
    check(text(`${WORK}/dots/real/b.css`) === `${L}\na {}`, 'symlink chain: the final target is edited');
    check(isLink(`${CONFIG}/gtk-4.0`) && isLink(`${WORK}/dots/gtk4/gtk.css`) && isLink(`${WORK}/dots/shared/a.css`),
        'symlink chain: every link is still a link');
    check(modeOf(`${WORK}/dots/real/b.css`) === 0o640, 'symlink chain: target mode kept');
    check(exists(`${WORK}/dots/gtk4/escapefromny/window-buttons.css`), 'our files go in the linked dir');
    check(!exists(OVERRIDES) && logs.some(m => m.includes('flatpak is not installed')), 'no flatpak: overrides untouched');
    check(list(`${WORK}/dots/real`).length === 1, 'no temp file beside the target');

    const r2 = remove(io);
    check(r2.errors.length === 0 && logs.some(m => m.includes('no import line to remove')),
        'remove with the dangling link: no error, noted');
    check(text(`${WORK}/dots/real/b.css`) === 'a {}', 'symlink chain: remove restores the target');
    check(isLink(`${WORK}/dots/gtk4/gtk.css`), 'symlink chain: still a link after remove');
    check(!exists(STATE_FILE), 'remove: nothing left recorded (gtk-3.0 never was), so no state file');
}

{
    // Our escapefromny/ dir is a link to a directory elsewhere: nothing goes through it.
    const io = fresh();
    withFlatpak(false);
    const target = `${WORK}/dots/efny4`;
    const ours = `${CONFIG}/gtk-4.0/escapefromny`;
    GLib.mkdir_with_parents(target, 0o755);
    link(ours, target);
    const r = apply(io, EXT);
    check(r.errors.length === 1 && /^gtk-4\.0: skipped: .*escapefromny is a symlink, not a directory/.test(r.errors[0]),
        'linked escapefromny: one error, for gtk-4.0');
    check(list(target).length === 0 && isLink(ours), 'linked escapefromny: nothing written into its target');
    check(!exists(CSS4) && text(CSS3) === `${L}\n`, 'linked escapefromny: no gtk-4.0 import; gtk-3.0 applied');
    check(JSON.stringify(Object.keys(JSON.parse(text(STATE_FILE)).toolkits)) === '["gtk-3.0"]',
        'linked escapefromny: nothing recorded for gtk-4.0');

    for (const name of SHIPPED_FILES['gtk-4.0']) put(`${target}/${name}`, 'kept');
    const r2 = remove(io);
    check(r2.errors.length === 0 && logs.some(m => m.includes(`${ours} is a symlink, not a directory; leaving it and its target alone`)),
        'linked escapefromny: remove notes it, no error');
    check(isLink(ours) && JSON.stringify(list(target)) === JSON.stringify([...SHIPPED_FILES['gtk-4.0']].sort()),
        'linked escapefromny: remove leaves the link and every file in its target');
    check(!exists(CSS3) && !exists(STATE_FILE), 'linked escapefromny: the rest is removed');
}

{
    const io = fresh();
    withFlatpak(false);
    put(CSS4, 'a {}\n', 0o444);
    const r = apply(io, EXT);
    check(r.errors.length === 1 && /read-only/.test(r.errors[0]), 'read-only gtk.css: one error, saying so');
    check(text(CSS4) === 'a {}\n' && modeOf(CSS4) === 0o444, 'read-only gtk.css: left as it was');
    check(text(CSS3) === `${L}\n`, 'read-only gtk.css: the other toolkit is applied');
}

{
    // The state cannot be saved (its dir is read-only) and nothing else would save it:
    // what apply would create is not created, so nothing is left unrecorded.
    const io = fresh();
    withFlatpak(false);
    wm.set_string(LAYOUT_KEY, OUR_LAYOUT);
    GLib.chmod(STATE, 0o500);
    const r = apply(io, EXT);
    GLib.chmod(STATE, 0o755);
    check(r.errors.length === 1 && r.errors[0].startsWith('recording the files we create'), 'unsavable state: one error, saying so');
    check(list(CONFIG).length === 0 && list(STATE).length === 0, 'unsavable state: no gtk dir, gtk.css or state created');
    check(apply(io, EXT).errors.length === 0 && remove(io).errors.length === 0 && list(CONFIG).length === 0,
        'unsavable state: once it saves, apply and remove leave nothing behind');
}

cleanUp();
if (finish() > 0) System.exit(1);
