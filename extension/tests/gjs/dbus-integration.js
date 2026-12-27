// D-Bus integration test for the cabbie transport and controller.
//
// Runs the compiled build/cabbie/{dbus,controller,tile-control}.js against
// a fake cabbie service on a private session bus, so it never touches a
// real session. Building needs node and running needs gjs:
//
//     just test-dbus-remote    (builds here, rsyncs, runs on buildserver)
//
// or, on a Linux host that already has build/:
//
//     just test-dbus
//
// The fake service (fake-cabbie.js) implements the interface from the M5/M7
// D-Bus contract and records every call with its GVariant type, so wrong
// signatures fail here instead of against the daemon.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import System from 'system';

import {createBus, glibTimer, onStatusChanged, watchDaemon} from '../../build/cabbie/dbus.js';
import {CabbieController} from '../../build/cabbie/controller.js';
import {MacKeysTile} from '../../build/cabbie/tile-control.js';
import {tileStateOf} from '../../build/cabbie/tile.js';
import {ERR, startService} from './fake-cabbie.js';

// This test owns com.escapefromny.cabbie.
// dbus-run-session puts its bus under /tmp; refuse anything else so a real
// session's daemon is never hit.
if (!(GLib.getenv('DBUS_SESSION_BUS_ADDRESS') ?? '').startsWith('unix:path=/tmp/')) {
    printerr('refusing to run outside dbus-run-session');
    System.exit(2);
}

// -- Harness ------------------------------------------------------------

let failures = 0;
let checks = 0;
function check(cond, what) {
    checks++;
    if (cond) print(`ok ${checks} - ${what}`);
    else {
        failures++;
        print(`not ok ${checks} - ${what}`);
    }
}
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

function sleep(ms) {
    return new Promise(r => GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
        r();
        return GLib.SOURCE_REMOVE;
    }));
}

async function waitFor(pred, what, ms = 2000) {
    for (let t = 0; t < ms; t += 10) {
        if (pred()) return true;
        await sleep(10);
    }
    check(false, `timed out waiting for ${what}`);
    return false;
}

const TERM = ['org.gnome.Ptyxis', 'org.gnome.Ptyxis', 'bash'];
const MAIL = ['org.mozilla.Thunderbird', 'thunderbird', 'Inbox'];

async function main() {
    const client = Gio.DBus.session;
    const logs = [];
    let window = TERM;
    let changes = 0;
    const saved = [];
    const makeController = (enabled, applied) => new CabbieController({
        bus: createBus(client, m => logs.push(m)),
        timer: glibTimer,
        readWindowFocus: () => window,
        onChanged: () => changes++,
        savePreference: e => saved.push(e),
        log: m => logs.push(m),
    }, enabled, applied);
    const controller = makeController(true, null);
    const unsubscribe = onStatusChanged(client, () => controller.statusChanged());
    const unwatch = watchDaemon(client, owner => controller.daemonAppeared(owner),
        () => controller.daemonVanished());

    // NO_AUTO_START with no owner: nothing is pushed, nothing starts.
    controller.focusChanged();
    await sleep(100);
    check(controller.model === null, 'no model while the daemon is absent');

    let svc = await startService();
    await waitFor(() => controller.model !== null, 'model after daemon appears');
    check(same(svc.calls.slice(0, 3), [['SetEnabled', true], ['SetFocus', ...TERM], ['Status']]),
        'appearance re-applies SetEnabled(true), pushes focus, reads Status');
    check(same(controller.model.features.map(f => [f.name, f.on]),
        [['macos_globals', true], ['terminal_ergo', true]]), 'features parsed from a{sb}');
    check(same(controller.model.choiceGroups.map(g => [g.name, g.value]),
        [['capslock_mode', 'caps'], ['option_chars', 'us']]), 'radio groups parsed from a{sas}');
    check(same(controller.applied, {owner: svc.conn.get_unique_name(), enabled: true}),
        'applied records the owner unique name from the name watcher');

    svc.calls = [];
    window = MAIL;
    controller.focusChanged();
    await sleep(20);
    check(svc.calls.length === 0, 'focus change not pushed before 50 ms');
    await waitFor(() => svc.calls.length > 0, 'debounced SetFocus');
    check(same(svc.calls, [['SetFocus', ...MAIL]]), 'debounced SetFocus carries (sss)');

    svc.calls = [];
    controller.setOverview(true);
    await waitFor(() => svc.calls.length > 0, 'overview push');
    check(same(svc.calls, [['SetFocus', 'org.gnome.Shell', 'gnome-shell', '']]),
        'overview pushes the gnome-shell tuple');
    controller.setOverview(false);
    await waitFor(() => svc.calls.length > 1, 'overview end push');
    check(same(svc.calls[1], ['SetFocus', ...MAIL]), 'overview end pushes the window again');

    svc.calls = [];
    controller.setSetting('capslock_mode', 'cmd');
    await waitFor(() => controller.model.choiceGroups[0].value === 'cmd', 'StatusChanged refresh');
    check(same(svc.calls[0], ['SetSetting', 'capslock_mode', 's', 'cmd']),
        'enum setting sent as variant s');
    controller.setSetting('multi_lang', true);
    await waitFor(() => svc.calls.some(c => c[1] === 'multi_lang'), 'bool SetSetting');
    check(same(svc.calls.find(c => c[1] === 'multi_lang'), ['SetSetting', 'multi_lang', 'b', true]),
        'boolean setting sent as variant b');
    check(svc.state.settings.multi_lang === true, 'daemon accepted the b variant');

    controller.setFeature('terminal_ergo', false);
    await waitFor(() => controller.model.features[1].on === false, 'feature refresh');
    check(true, 'SetFeature round-trips through StatusChanged');

    controller.setFeature('no_such_feature', true);
    await waitFor(() => logs.some(l => l.includes('SetFeature failed')), 'error logged');
    check(logs.some(l => l.includes(`${ERR}.UnknownFeature`)), 'daemon error is logged, not thrown');

    // Emergency release: the daemon disables itself. The item shows it, and a
    // click resumes without touching the preference.
    svc.state.enabled = false;
    svc.changed();
    await waitFor(() => controller.model.enabled === false, 'daemon enabled false in the model');
    check(same(controller.toggle, {label: 'Mac keys paused', checked: false, action: 'reapply'}),
        'emergency release shows Mac keys paused');

    // Unlock: GNOME re-enables the extension, so a new controller meets the
    // same daemon. It must not re-send the preference.
    svc.calls = [];
    const unlocked = makeController(true, controller.applied);
    const unwatchUnlocked = watchDaemon(client, owner => unlocked.daemonAppeared(owner), () => {});
    await waitFor(() => unlocked.model !== null, 'model in the unlocked controller');
    check(same(svc.calls, [['SetFocus', ...MAIL], ['Status']]),
        'same owner after unlock gets focus and Status, not SetEnabled');
    check(unlocked.toggle.label === 'Mac keys paused', 'still paused after unlock');
    unwatchUnlocked();
    unlocked.stop(false);
    // Its stop is not a lock, so it pushes the no-source tuple; let that land
    // before the next block clears the log.
    await waitFor(() => svc.calls.length > 2, 'no-source push from the unlocked controller');

    svc.calls = [];
    controller.activateToggle();
    await waitFor(() => svc.calls.length >= 2, 'resume');
    check(same(svc.calls, [['SetEnabled', true], ['SetFocus', ...MAIL]]),
        'resume sends SetEnabled(true) and pushes focus');
    check(saved.length === 0 && controller.enabled, 'resume keeps the preference');

    svc.calls = [];
    controller.setEnabled(false);
    window = TERM;
    controller.focusChanged();
    await sleep(150);
    check(same(svc.calls, [['SetEnabled', false]]), 'off sends SetEnabled(false) and no focus');

    // Daemon restart: the off preference is re-applied to the new owner.
    svc.close();
    await waitFor(() => controller.model === null, 'model cleared on vanish');
    svc = await startService();
    await waitFor(() => controller.model !== null, 'model after restart');
    check(same(svc.calls, [['SetEnabled', false], ['Status']]),
        'restart re-applies SetEnabled(false) and pushes no focus');
    check(same(controller.applied, {owner: svc.conn.get_unique_name(), enabled: false}),
        'applied follows the new owner');

    controller.setEnabled(true);
    await waitFor(() => svc.calls.length >= 4, 'on after restart');
    check(same(svc.calls.slice(2), [['SetEnabled', true], ['SetFocus', ...TERM]]),
        'on sends SetEnabled(true) and pushes focus');

    svc.calls = [];
    controller.stop(true);
    await waitFor(() => svc.calls.length > 0, 'lock push on stop');
    check(same(svc.calls, [['SetFocus', 'org.gnome.Shell', 'gnome-shell', '']]),
        'stop for a lock pushes the gnome-shell tuple');
    unwatch();
    unsubscribe();

    // Re-enabled after the unlock, then disabled without a lock: no focus
    // source is left, so the daemon gets the empty tuple (gui, empty app).
    const reenabled = makeController(true, controller.applied);
    const unwatchReenabled = watchDaemon(client, owner => reenabled.daemonAppeared(owner), () => {});
    await waitFor(() => reenabled.model !== null, 'model in the re-enabled controller');
    svc.calls = [];
    reenabled.stop(false);
    await waitFor(() => svc.calls.length > 0, 'no-source push on stop');
    check(same(svc.calls, [['SetFocus', '', '', '']]),
        'stop without a lock pushes the no-source tuple');
    unwatchReenabled();

    svc.close();
    await tileOverDbus(client);
}

// The "Mac keys" Quick Settings tile driven by the name watcher and
// StatusChanged, with a recording stand-in for the shell side.
async function tileOverDbus(client) {
    let controller = null;
    const listeners = new Set();
    const shell = {
        renders: [], handlers: null, keys: new Map(), destroyed: false,
        addTile(handlers) {
            this.handlers = handlers;
            return {render: (view, entries) => this.renders.push({view, entries}),
                destroy: () => (this.destroyed = true)};
        },
        addKeybinding(name, handler) { this.keys.set(name, handler); },
        removeKeybinding(name) { this.keys.delete(name); },
        get last() { return this.renders.at(-1); },
    };
    controller = new CabbieController({
        bus: createBus(client, () => {}),
        timer: glibTimer,
        readWindowFocus: () => TERM,
        onChanged: () => [...listeners].forEach(l => l()),
        savePreference: e => controller.setEnabled(e),
    }, true, null);
    const tile = new MacKeysTile({
        tileState: () => tileStateOf(controller),
        subscribe: l => (listeners.add(l), () => listeners.delete(l)),
        activateToggle: () => controller.activateToggle(),
        setFeature: (n, on) => controller.setFeature(n, on),
        setSetting: (n, v) => controller.setSetting(n, v),
    }, shell);
    const unsubscribe = onStatusChanged(client, () => controller.statusChanged());
    const unwatch = watchDaemon(client, owner => controller.daemonAppeared(owner),
        () => controller.daemonVanished());
    tile.start();
    await sleep(50);
    check(shell.last.view.subtitle === 'Not running' && shell.last.view.checked &&
        !shell.last.view.menuEnabled, 'tile: absent daemon shows Not running, no menu');

    const svc = await startService();
    await waitFor(() => shell.last.view.menuEnabled, 'tile menu after the daemon appears');
    check(same(shell.last.view, {title: 'Mac keys', subtitle: null, checked: true,
        action: 'preference', menuEnabled: true}), 'tile: present and on');
    check(same(shell.last.entries.filter(e => e.kind !== 'section').map(e => e.label),
        ['macOS global shortcuts', 'Terminal shortcuts', 'Caps Lock', 'Cmd', 'Off', 'U.S.',
            'ABC Extended']), 'tile: menu lists the features and both radio groups');

    svc.calls = [];
    shell.handlers.click();
    await waitFor(() => svc.calls.length > 0, 'SetEnabled from a tile click');
    check(same(svc.calls, [['SetEnabled', false]]), 'tile click turns the preference off');
    svc.changed();
    await waitFor(() => !shell.last.view.checked, 'tile unchecked after StatusChanged');

    svc.calls = [];
    shell.keys.get('toggle-mac-keys')();
    await waitFor(() => svc.calls.length >= 2, 'SetEnabled from the keybinding');
    check(same(svc.calls, [['SetEnabled', true], ['SetFocus', ...TERM]]),
        'toggle keybinding turns it back on, like a click');

    svc.calls = [];
    shell.handlers.choose(shell.last.entries.find(e => e.label === 'Cmd').action);
    await waitFor(() => svc.calls.length > 0, 'SetSetting from the tile menu');
    check(same(svc.calls[0], ['SetSetting', 'capslock_mode', 's', 'cmd']),
        'tile menu radio sends SetSetting');

    svc.close();
    await waitFor(() => shell.last.view.subtitle === 'Not running', 'tile after the daemon vanishes');
    check(same(shell.last.entries, []), 'tile: menu emptied when the daemon vanishes');

    tile.stop();
    check(shell.destroyed && shell.keys.size === 0 && listeners.size === 0,
        'tile stop destroys the tile, removes the keybinding and the listener');
    unwatch();
    unsubscribe();
    controller.stop(false);
}

const loop = new GLib.MainLoop(null, false);
let crashed = null;
main().catch(e => {
    crashed = e;
}).finally(() => loop.quit());
loop.run();
if (crashed) {
    printerr(`crashed: ${crashed}\n${crashed.stack}`);
    System.exit(1);
}
print(`1..${checks}`);
print(failures === 0 ? `# all ${checks} passed` : `# ${failures} of ${checks} failed`);
System.exit(failures === 0 ? 0 : 1);
