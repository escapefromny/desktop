import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {SHIPPED_FILES, TOOLKITS} from '../src/window-buttons/shipped.js';
import {
    halfBlack, hex, parseSheet, parseXml, read, sheetOf, stripComments,
} from './window-buttons-css-support.js';

const BUTTONS = ['close', 'minimize', 'maximize'] as const;
type Button = typeof BUTTONS[number];
const GLYPH: Record<Button, string> = {close: 'close.svg', minimize: 'minimize.svg', maximize: 'zoom.svg'};
const FILL: Record<Button, string> = {close: 'efny_close', minimize: 'efny_minimize', maximize: 'efny_zoom'};
const STARTING = new Map([
    ['efny_close', '#FF5F57'], ['efny_close_ring', '#E2463F'],
    ['efny_minimize', '#FEBC2E'], ['efny_minimize_ring', '#E1A116'],
    ['efny_zoom', '#28C840'], ['efny_zoom_ring', '#12AC28'],
]);
const glyphs = (t: typeof TOOLKITS[number]) => SHIPPED_FILES[t].filter(n => n !== 'window-buttons.css');

describe('shipped files and url()s', () => {
    for (const t of TOOLKITS) {
        test(`${t}: every url() names a shipped glyph and every glyph is used`, () => {
            const sheet = sheetOf(t);
            for (const u of sheet.urls) {
                assert.match(u, /^[A-Za-z0-9_-]+\.svg$/, `url("${u}") is a bare file name next to the stylesheet`);
                assert.ok(SHIPPED_FILES[t].includes(u), `url("${u}") is in SHIPPED_FILES['${t}']`);
            }
            assert.deepEqual([...new Set(sheet.urls)].sort(), glyphs(t).sort());
        });

        test(`${t}: the stylesheet imports nothing and uses only url() for images`, () => {
            const css = stripComments(read(t, 'window-buttons.css'));
            assert.doesNotThrow(() => parseSheet(css));
            assert.equal(/@import/.test(css), false);
            assert.equal(/-gtk-icon-source|-gtk-icontheme|-gtk-scaled|file:/.test(css), false);
        });
    }

    test('both toolkits ship the same glyphs, byte for byte', () => {
        assert.deepEqual(glyphs('gtk-3.0').sort(), glyphs('gtk-4.0').sort());
        for (const g of glyphs('gtk-4.0')) assert.equal(read('gtk-3.0', g), read('gtk-4.0', g), g);
    });
});

describe('selectors', () => {
    test('GTK 4 selects through windowcontrols only, never the header bar', () => {
        for (const rule of sheetOf('gtk-4.0').rules) {
            for (const sel of rule.selectors) {
                if (sel === 'windowcontrols') continue;
                assert.match(sel, /^windowcontrols(:backdrop)?(:hover)? > button\.(close|minimize|maximize)(:active)? > image$|^windowcontrols > button\.(close|minimize|maximize)$/, sel);
            }
        }
    });

    test('GTK 3 always writes button.titlebutton under headerbar and .titlebar, both forms in every rule', () => {
        for (const rule of sheetOf('gtk-3.0').rules) {
            const forms = {headerbar: [] as string[], '.titlebar': [] as string[]};
            for (const sel of rule.selectors) {
                const m = /^(headerbar|\.titlebar) (button\.titlebutton\.(close|minimize|maximize)(:backdrop)?(:hover)?(:active)?( > image)?)$/.exec(sel);
                assert.ok(m, sel);
                forms[m[1] as 'headerbar' | '.titlebar'].push(m[2]);
            }
            assert.deepEqual(forms.headerbar, forms['.titlebar']);
        }
    });
});

describe('glyph SVGs', () => {
    const ALLOWED = new Set(['svg', 'path', 'g', 'circle', 'rect', 'line', 'polygon', 'polyline']);
    for (const t of TOOLKITS) {
        for (const g of glyphs(t)) {
            test(`${t}/${g} is a well-formed, self-contained 12 px SVG`, () => {
                const els = parseXml(read(t, g));
                const root = els[0];
                assert.equal(root.name, 'svg');
                assert.equal(root.attrs.get('xmlns'), 'http://www.w3.org/2000/svg');
                assert.equal(root.attrs.get('width'), '12');
                assert.equal(root.attrs.get('height'), '12');
                assert.equal(root.attrs.get('viewBox'), '0 0 12 12');
                for (const el of els) {
                    assert.ok(ALLOWED.has(el.name), `<${el.name}> is a plain shape element`);
                    for (const [name, value] of el.attrs) {
                        assert.equal(/href|^style$|^on/i.test(name), false, `${el.name} has no ${name}`);
                        if (!(el === root && name === 'xmlns'))
                            assert.equal(/url\(|:\/\/|data:/i.test(value), false, `${el.name} ${name} refers to nothing outside`);
                    }
                }
                assert.equal(/<!|<\?|<!\[CDATA\[/.test(read(t, g)), false, 'no doctype, prolog or CDATA');
            });
        }
    }

    for (const b of BUTTONS) {
        test(`${GLYPH[b]} is drawn in a 50 % black tint of the ${b} colour`, () => {
            const want = halfBlack(STARTING.get(FILL[b])!);
            const paints = parseXml(read('gtk-4.0', GLYPH[b]))
                .flatMap(el => ['fill', 'stroke'].map(a => el.attrs.get(a)))
                .filter((v): v is string => v !== undefined && v !== 'none');
            assert.ok(paints.length > 0);
            for (const p of paints) assert.equal(hex(p), want);
        });
    }

    test('halfBlack halves each channel, rounding half up', () => {
        assert.equal(halfBlack('#FF5F57'), '#80302C');
        assert.equal(halfBlack('#fff'), '#808080');
        assert.equal(halfBlack('#000000'), '#000000');
        assert.throws(() => halfBlack('red'));
    });

    test('the XML check rejects what a self-contained SVG must not have', () => {
        assert.equal(parseXml('<svg><path d="M0 0"/></svg>').length, 2);
        for (const bad of [
            '<svg><path></svg>', '<svg></svg><svg></svg>', '<svg>&ext;</svg>', '<svg a="1" a="2"></svg>',
            '<svg>', 'text<svg></svg>', '<svg><path d="x"></g></svg>', '<svg a=1></svg>',
        ]) assert.throws(() => parseXml(bad), undefined, bad);
    });
});

describe('colours', () => {
    for (const t of TOOLKITS) {
        test(`${t}: the starting colours are @define-color values at the top`, () => {
            const sheet = sheetOf(t);
            assert.ok(sheet.lastDefineBeforeRules);
            for (const [name, value] of STARTING) assert.equal(sheet.defines.get(name), value, name);
        });

        test(`${t}: every named colour used is defined here or by the theme, and every one defined is used`, () => {
            const css = stripComments(read(t, 'window-buttons.css'));
            const sheet = sheetOf(t);
            const used = new Set([...css.matchAll(/@([A-Za-z0-9_]+)/g)].map(m => m[1]).filter(n => n !== 'define' && n !== 'media'));
            for (const n of used) assert.ok(sheet.defines.has(n) || n.startsWith('theme_'), n);
            for (const n of sheet.defines.keys()) assert.ok(used.has(n) || [...sheet.defines.values()].some(v => v.includes(`@${n}`)), n);
        });
    }

    test('GTK 4 has separate light and dark backdrop greys', () => {
        const d = sheetOf('gtk-4.0').defines;
        for (const n of ['efny_backdrop_light', 'efny_backdrop_light_ring', 'efny_backdrop_dark', 'efny_backdrop_dark_ring'])
            assert.match(d.get(n) ?? '', /^#[0-9A-F]{6}$/, n);
        assert.notEqual(d.get('efny_backdrop_light'), d.get('efny_backdrop_dark'));
    });

    test('GTK 3 takes its backdrop grey from the theme\'s unfocused colours', () => {
        const d = sheetOf('gtk-3.0').defines;
        assert.match(d.get('efny_backdrop') ?? '', /^mix\(@theme_unfocused_bg_color, @theme_unfocused_fg_color, 0\.\d+\)$/);
        // A darker ring in light and dark themes alike.
        assert.match(d.get('efny_backdrop_ring') ?? '', /^shade\(@efny_backdrop, 0\.\d+\)$/);
    });
});
