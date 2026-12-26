// Goes through `efny-menubar --demo`: one of every kind of item.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const {KEY_Down, KEY_Left, KEY_Right, KEY_Return, KEY_End} = Clutter;

export async function runDemo(t, bin, place, windows, sleep, until) {
    // The desktop portal, which says when settings change.
    for (const [name, wait] of [['xdg-desktop-portal-gnome', 0], ['xdg-desktop-portal-gtk', 1000], ['xdg-desktop-portal', 1500]]) {
        t._spawn([`/usr/libexec/${name}`], name);
        await sleep(wait);
    }
    const before = new Set(windows());
    const log = `${GLib.getenv('PROBE_OUT')}/demo.log`;
    const l = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    l.set_stderr_file_path(log);
    const proc = l.spawnv([bin, '--demo']);
    const find = () => windows().find(w => !before.has(w));
    await until(() => find()?.get_frame_rect().width > 1, 10000);
    t._bar = find();
    await sleep(500);
    t._bar.move_frame(false, place.x, place.y);
    t._bar.make_above();
    await sleep(500);
    const last = () => new TextDecoder().decode(GLib.file_get_contents(log)[1]).trim().split('\n').pop();
    const keys = async (...syms) => {
        for (const sym of syms)
            await t._key(sym);
    };
    // Opens the menu `n` titles after the app's (or before it, going round the
    // end, which steps over the Submenus menu), with its first row lit.
    const open = async n => {
        await t._click(place.app, place.y + 16);
        await keys(...Array(Math.abs(n)).fill(n < 0 ? KEY_Left : KEY_Right));
        if (n === 0)
            await keys(KEY_Down);
    };

    if (GLib.getenv('PROBE_SOAK')) {
        // Memory after more and more menus: it should level off.
        const mem = () => /RssAnon:\s+(\d+)/.exec(new TextDecoder().decode(GLib.file_get_contents(`/proc/${proc.get_identifier()}/status`)[1]))[1] / 1024;
        const seen = [Math.round(mem())];
        for (let i = 1; i <= 150; i++) {
            await t._move(place.app, place.y + 16);
            await t._press(true);
            await t._press(false);
            await t._move(place.app + 100 + i % 3 * 80, place.y + 16);
            await t._key(Clutter.KEY_Escape);
            if (i % 25 === 0)
                seen.push(Math.round(mem()));
        }
        t._check('memory levels off', seen.at(-1) - seen.at(-3) < 5, `${seen} MB`);
        proc.force_exit();
        return;
    }

    await open(2);
    await t._shot('demo-1-checks');
    await keys(KEY_Return);
    t._check('a checkbox is chosen by keyboard', /chose Show Toolbar$/.test(last()), last());
    await open(2);
    await keys(KEY_Down, KEY_Down, KEY_Down, KEY_Down, KEY_Down, KEY_Return);
    t._check('a radio item too', /chose Large$/.test(last()), last());
    await open(2);
    await t._shot('demo-2-changed');
    await keys(Clutter.KEY_Escape);

    await open(3);
    await keys(KEY_Down, KEY_Right, KEY_Right, KEY_Right);
    await t._shot('demo-3-three-deep');
    await keys(KEY_Return);
    t._check('an item three flyouts down is chosen', /chose The Bottom$/.test(last()), last());
    await open(3);
    await keys(KEY_Down, KEY_Down, KEY_Down, KEY_Down, KEY_Right);
    await sleep(1000);
    await t._shot('demo-4-slow');
    await keys(KEY_Return);
    t._check('a slow submenu arrives', /chose It Came$/.test(last()), last());

    // The blink and the fade, frame by frame.
    await open(2);
    t._kbd.notify_keyval(GLib.get_monotonic_time(), KEY_Return, Clutter.KeyState.PRESSED);
    t._kbd.notify_keyval(GLib.get_monotonic_time(), KEY_Return, Clutter.KeyState.RELEASED);
    const start = GLib.get_monotonic_time();
    const seen = [];
    while (t._popups().length && seen.length < 60) {
        seen.push(Math.round((GLib.get_monotonic_time() - start) / 1000));
        await t._shot(`leave-${String(seen.length).padStart(2, '0')}`);
    }
    t._check('a chosen menu blinks, fades and goes', seen.length > 3 && t._popups().length === 0, seen);
    // Another menu opened while one fades takes its popup over and stays.
    const escape = () => {
        t._kbd.notify_keyval(GLib.get_monotonic_time(), Clutter.KEY_Escape, Clutter.KeyState.PRESSED);
        t._kbd.notify_keyval(GLib.get_monotonic_time(), Clutter.KEY_Escape, Clutter.KeyState.RELEASED);
    };
    await open(2);
    escape();
    await sleep(20);
    t._check('it is still fading', t._popups().length === 1);
    await t._click(place.app, place.y + 16);
    await sleep(400);
    t._check('a menu opened during a fade stays', t._popups().length === 1);
    await keys(Clutter.KEY_Escape);
    await sleep(300);

    // A click on an app under a fading menu.
    const app = windows.all().find(w => /TextEditor/i.test(w.get_wm_class() ?? ''));
    await open(2);
    escape();
    await sleep(20);
    const r = app.get_frame_rect();
    await t._click(r.x + r.width - 200, r.y + r.height - 100);
    // Known limit: the popup holds the pointer until it is gone, so the click
    // only ends the fade. The app gets the next one.
    t._check('a click elsewhere ends a fade', t._popups().length === 0);
    await t._click(r.x + r.width - 200, r.y + r.height - 100);
    t._check('and the next one reaches the app', global.display.focus_window === app, global.display.focus_window?.get_wm_class() ?? 'none');
    await sleep(300);

    await open(-15);
    await t._shot('demo-5-keys');
    await keys(KEY_Right);
    await t._shot('demo-6-text');
    await keys(KEY_Right, KEY_End);
    await t._shot('demo-7-long');
    await keys(Clutter.KEY_Home);
    // Rest on the arrow at the bottom: it scrolls to the end by itself.
    await t._move(place.x + 450, place.y + 32 + global.stage.height - 32 - 20);
    await sleep(200);
    await t._shot('demo-8-creeping');
    await keys(Clutter.KEY_Escape);
    await sleep(300);
    t._check('the demo closes its menus', t._popups().length === 0);
    // The clock is the last title: one before the skull, going round.
    await open(-2);
    await sleep(300);
    await t._shot('demo-9-clock');
    await keys(Clutter.KEY_Page_Down);
    await t._shot('demo-10-next-month');
    await keys(Clutter.KEY_Escape);
    await sleep(300);
    t._check('the clock closes its menu too', t._popups().length === 0);
    await open(-8);
    await sleep(200);
    await t._shot('demo-13-tray');
    await keys(KEY_Return);
    t._check('a tray item is chosen', /chose Open Window$/.test(last()), last());

    // The volume: the slider by pointer, then an output by keyboard.
    await open(-4);
    await sleep(200);
    // Too wide to hang from its icon, so its right side is at the bar's end:
    // 8 of margin, 282 wide, a frame of 6. See slider.rs for the rest.
    const left = place.x + 1140 - 8 - 282 + 6;
    const slider = {x: left + 46, w: 162, y: place.y + 34 + 6 + 21, speaker: left + 18};
    await t._shot('volume-menu');
    await t._move(slider.x + slider.w * 0.25, slider.y);
    await t._press(true);
    for (let i = 1; i <= 10; i++)
        await t._move(slider.x + slider.w * (0.25 + i * 0.05), slider.y + i * 20);
    await t._shot('volume-dragged');
    await t._press(false);
    await sleep(200);
    const wished = () => Number(/wished Level\((.*)\)$/.exec(last())?.[1]);
    t._check('the knob follows the pointer, off the menu too', Math.abs(wished() - 0.75) < 0.02 && t._popups().length === 1, last());
    await t._click(slider.speaker, slider.y);
    t._check('the speaker mutes', /wished Mute\(true\)$/.test(last()), last());
    await t._shot('volume-muted');
    await keys(KEY_Down, KEY_Down, KEY_Return);
    t._check('an output is chosen', /wished Output .*Headphones/.test(last()), last());
    await sleep(300);

    // Wi-Fi: a wrong password, then the right one, by keyboard alone.
    const type = async text => {
        for (const c of text)
            await t._key(Clutter.unicode_to_keysym(c.codePointAt(0)));
    };
    await open(-5);
    await sleep(200);
    await t._shot('wifi-menu');
    await keys(KEY_Down, KEY_Down, KEY_Down, KEY_Return);
    await type('not this');
    await t._shot('wifi-field');
    await keys(KEY_Return);
    await t._shot('wifi-joining');
    t._check('a password is sent, and is not in the log', /wished Join .*Some\(Secret\)/.test(last()), last());
    await sleep(1300);
    await t._shot('wifi-wrong');
    await keys(KEY_Down, KEY_Down, KEY_Down, KEY_Down, KEY_Return);
    await type('password');
    await keys(KEY_Return);
    await sleep(1500);
    await t._shot('wifi-joined');
    t._check('the menu is open all along', t._popups().length === 1);
    await keys(Clutter.KEY_Escape);
    await sleep(300);

    // The cable: its icon and menu in every state. The last title's menu.
    for (let i = 1; i <= 6; i++) {
        await open(-12);
        await keys(...Array(i % 6).fill(KEY_Down), KEY_Return);
        await sleep(400);
        await open(-5);
        await sleep(200);
        await t._shot(`net-${i % 6}`);
        await keys(Clutter.KEY_Escape);
        await sleep(300);
    }
    const all6 = new TextDecoder().decode(GLib.file_get_contents(log)[1]).match(/chose (Wi-Fi Alone|(No )?Cable.*)/g) ?? [];
    t._check('the network takes every state', new Set(all6).size === 6, all6);

    // Bluetooth: one device that comes, and one that is out of reach.
    await open(-6);
    await sleep(200);
    await t._shot('bluetooth-menu');
    await keys(KEY_Down, KEY_Down, KEY_Return);
    t._check('a device is asked for', /wished Connect\("MX Master 3S"\)$/.test(last()), last());
    await t._shot('bluetooth-connecting');
    await sleep(1400);
    await keys(KEY_Down, KEY_Return);
    await sleep(1500);
    await t._shot('bluetooth-away');
    await keys(Clutter.KEY_Up, Clutter.KEY_Up, KEY_Return);
    t._check('a connected one is let go', /wished Disconnect\("Headphones"\)$/.test(last()), last());
    await keys(Clutter.KEY_Up, KEY_Return);
    t._check('the switch turns it off', /wished On\(false\)$/.test(last()), last());
    await sleep(300);
    await t._shot('bluetooth-off');
    t._check('its menu is open all along', t._popups().length === 1);
    await keys(KEY_Return, Clutter.KEY_Escape);
    await sleep(300);

    // The battery, beside the clock, in each state.
    await open(-3);
    await sleep(200);
    await t._shot('battery-menu');
    // The first row that can be chosen is Power Saver.
    await keys(KEY_Return);
    t._check('a power mode is chosen', /mode power-saver$/.test(last()), last());
    await sleep(300);
    for (let i = 0; i < 7; i++) {
        await open(1);
        await keys(...Array(i).fill(KEY_Down), KEY_Return);
        await sleep(400);
        await t._shot(`battery-${i}`);
    }
    t._check('the battery takes every state', /chose No Battery$/.test(last()), last());
    await open(1);
    await keys(KEY_Down, KEY_Down, KEY_Down, KEY_Return);

    // The clock's settings, changed while it runs.
    const desktop = new Gio.Settings({schema_id: 'org.gnome.desktop.interface'});
    desktop.set_string('clock-format', '24h');
    desktop.set_boolean('clock-show-weekday', true);
    desktop.set_boolean('clock-show-seconds', true);
    desktop.set_boolean('show-battery-percentage', true);
    const all = /following .*twelve: false, date: true, weekday: true, seconds: true/;
    t._check('the clock follows its settings', await until(() => all.test(last()), 4000), last());
    await sleep(300);
    await t._shot('demo-11-seconds');
    await sleep(2000);
    await t._shot('demo-12-later');
    proc.force_exit();
    await until(() => !find());
}
