// What the bar looks like on one wallpaper and another.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

// In the bar where there is nothing, and the rows through the skull.
const EMPTY = [640, 16], SKULL = [[18, 34], [8, 24]];
const PICTURE = '/usr/share/backgrounds/Resolute_Raccoon_Wallpaper_Light_3840x2160.png';

export async function runLook(t, settings, sleep, until) {
    const wallpaper = new Gio.Settings({schema_id: 'org.gnome.desktop.background'});
    const pixel = (x, y) => new Promise(res => new Shell.Screenshot().pick_color(x, y, (o, r) => {
        const [, c] = o.pick_color_finish(r);
        res((c.red + c.green + c.blue) / 3);
    }));
    // The darkest and lightest there is where the skull is.
    const skull = async () => {
        const seen = [];
        for (let x = SKULL[0][0]; x < SKULL[0][1]; x += 2) {
            for (let y = SKULL[1][0]; y < SKULL[1][1]; y += 2)
                seen.push(await pixel(x, y));
        }
        return [Math.min(...seen), Math.max(...seen)];
    };
    const look = async () => {
        await sleep(1200);
        const [dark, light] = await skull();
        return {bar: Math.round(await pixel(...EMPTY)), dark: Math.round(dark), light: Math.round(light)};
    };
    const plain = color => {
        wallpaper.set_string('picture-options', 'none');
        wallpaper.set_string('primary-color', color);
    };
    const near = (a, b) => Math.abs(a - b) <= 8;
    await t._move(640, 500);

    settings.set_int('menubar-opacity', 50);
    plain('#ffffff');
    let l = await look();
    t._check('on a white wallpaper the bar is white, and what is on it black', near(l.bar, 255) && l.dark < 40, l);
    plain('#808080');
    l = await look();
    t._check('on a grey one it is darker than that, with white on it', near(l.bar, 64) && l.light > 215, l);
    plain('#000000');
    l = await look();
    t._check('on a black one it is black, with white on it', near(l.bar, 0) && l.light > 215, l);

    settings.set_int('menubar-opacity', 0);
    plain('#ffe0c0');
    l = await look();
    t._check('at 0% it is only the wallpaper', near(l.bar, (255 + 224 + 192) / 3) && l.dark < 40, l);
    Main.overview.show();
    await until(() => Main.overview.visible && !Main.overview.animationInProgress);
    l = await look();
    t._check('in the overview it has white on it whatever the wallpaper', l.light > 215, l);
    Main.overview.hide();
    await until(() => !Main.overview.visible);

    // A light desktop's is light, and a dark one's black.
    settings.set_int('menubar-opacity', 100);
    const light = {light: [235, true], kde: [228, true]}[GLib.getenv('PROBE_LOOK')] ?? [0, false];
    for (const color of ['#ffffff', '#000000']) {
        plain(color);
        l = await look();
        t._check(`solid, it goes by the desktop and not by ${color}`, near(l.bar, light[0]) && (light[1] ? l.dark < 40 : l.light > 215), l);
    }

    settings.set_int('menubar-opacity', 50);
    if (GLib.file_test(PICTURE, GLib.FileTest.EXISTS)) {
        wallpaper.set_string('picture-uri', `file://${PICTURE}`);
        wallpaper.set_string('picture-uri-dark', `file://${PICTURE}`);
        wallpaper.set_string('picture-options', 'zoom');
        await sleep(2500);
        await t._shot('look-picture');
    }
    // Black to white from left to right, to see it blurred.
    wallpaper.set_string('picture-options', 'none');
    wallpaper.set_string('primary-color', '#d02060');
    wallpaper.set_string('secondary-color', '#20c0f0');
    wallpaper.set_string('color-shading-type', 'horizontal');
    await sleep(1500);
    await t._shot('look-colours');
    for (const key of ['picture-options', 'primary-color', 'secondary-color', 'color-shading-type', 'picture-uri', 'picture-uri-dark'])
        wallpaper.reset(key);
    settings.reset('menubar-opacity');
    await sleep(500);
}
