// What each stylesheet resolves to for every button state, through a small
// cascade over the widget paths GTK builds: the CSS node trees GTK 3 and
// GTK 4 build for header-bar buttons. These check that each state picks the
// intended rule.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {computed, type Node, sheetOf} from './window-buttons-css-support.js';

const BUTTONS = ['close', 'minimize', 'maximize'] as const;
type Button = typeof BUTTONS[number];
const GLYPH: Record<Button, string> = {close: 'close.svg', minimize: 'minimize.svg', maximize: 'zoom.svg'};
const FILL: Record<Button, string> = {close: 'efny_close', minimize: 'efny_minimize', maximize: 'efny_zoom'};

const n = (name: string, classes: string[] = [], states: string[] = []): Node => ({name, classes, states});

interface State {
    label: string;
    backdrop: boolean;
    /** Pointer over the button group (GTK 4: windowcontrols:hover). */
    group: boolean;
    /** Pointer over this button. */
    over: boolean;
    pressed: boolean;
    dark: boolean;
}
const S = (label: string, backdrop: boolean, group: boolean, over: boolean, pressed: boolean, dark = false): State =>
    ({label, backdrop, group, over, pressed, dark});
const STATES: State[] = [
    S('focused, idle', false, false, false, false),
    S('focused, pointer over another button', false, true, false, false),
    S('focused, pointer over this button', false, true, true, false),
    S('focused, pressed', false, true, true, true),
    S('focused, pressed then dragged off', false, false, false, true),
    S('backdrop', true, false, false, false),
    S('backdrop, dark', true, false, false, false, true),
    S('backdrop, pointer over another button', true, true, false, false),
    S('backdrop, pointer over this button', true, true, true, false),
    S('backdrop, pointer over this button, dark', true, true, true, false, true),
    S('backdrop, pressed', true, true, true, true),
    S('focused, idle, dark', false, false, false, false, true),
];
const st = (s: State, ...extra: string[]) => [...(s.backdrop ? ['backdrop'] : []), ...extra];

// -- GTK 4 ----------------------------------------------------------------

const gtk4 = sheetOf('gtk-4.0');
const ABOVE_CONTROLS: Record<string, (s: State) => Node[]> = {
    'GtkHeaderBar': s => [n('window', ['background', 'csd'], st(s)), n('headerbar', ['titlebar'], st(s)),
        n('windowhandle', [], st(s)), n('box', [], st(s)), n('box', ['horizontal', 'start'], st(s))],
    'AdwHeaderBar': s => [n('window', ['background'], st(s)), n('toolbarview', [], st(s)),
        n('headerbar', [], st(s)), n('windowhandle', [], st(s)), n('box', [], st(s)), n('widget', [], st(s)),
        n('box', ['horizontal', 'start'], st(s))],
    'default decoration (X11 frames)': s => [n('window', [], st(s)),
        n('headerbar', ['titlebar', 'default-decoration'], st(s)), n('windowhandle', [], st(s)),
        n('box', [], st(s)), n('box', ['horizontal', 'start'], st(s))],
};
function gtk4Path(kind: string, b: string, s: State, image = true): Node[] {
    const path = [...ABOVE_CONTROLS[kind](s),
        n('windowcontrols', ['start'], st(s, ...(s.group ? ['hover'] : []))),
        n('button', ['image-button', b], st(s, ...(s.over ? ['hover'] : []), ...(s.pressed ? ['active'] : [])))];
    return image ? [...path, n('image', [], st(s))] : path;
}

function expected4(b: Button, s: State) {
    const lit = s.group || !s.backdrop;
    const fill = s.group && s.over && s.pressed ? `mix(@${FILL[b]}, black, 0.15)` : lit ? `@${FILL[b]}` :
        s.dark ? '@efny_backdrop_dark' : '@efny_backdrop_light';
    const ring = s.group && s.over && s.pressed ? `mix(@${FILL[b]}_ring, black, 0.15)` : lit ? `@${FILL[b]}_ring` :
        s.dark ? '@efny_backdrop_dark_ring' : '@efny_backdrop_light_ring';
    return {fill, ring: `inset 0 0 0 1px ${ring}`, glyph: s.group ? `url("${GLYPH[b]}")` : 'none'};
}

describe('GTK 4 states', () => {
    for (const kind of Object.keys(ABOVE_CONTROLS)) {
        for (const b of BUTTONS) {
            test(`${kind}, ${b}: colour, ring and glyph in every state`, () => {
                for (const s of STATES) {
                    const p = gtk4Path(kind, b, s);
                    const want = expected4(b, s);
                    assert.equal(computed(gtk4, p, 'background-color', s.dark), want.fill, s.label);
                    assert.equal(computed(gtk4, p, 'box-shadow', s.dark), want.ring, s.label);
                    assert.equal(computed(gtk4, p, 'background-image', s.dark), want.glyph, s.label);
                }
            });

            test(`${kind}, ${b}: stock icon hidden and sizes fixed in every state`, () => {
                const idleImg = gtk4Path(kind, b, STATES[0]);
                const idleBtn = gtk4Path(kind, b, STATES[0], false);
                for (const s of STATES) {
                    const img = gtk4Path(kind, b, s);
                    const btn = gtk4Path(kind, b, s, false);
                    assert.equal(computed(gtk4, img, 'color', s.dark), 'transparent', s.label);
                    for (const prop of ['min-width', 'min-height', 'padding', 'margin', 'border', '-gtk-icon-size']) {
                        assert.equal(computed(gtk4, img, prop, s.dark), computed(gtk4, idleImg, prop), `image ${prop}, ${s.label}`);
                        assert.equal(computed(gtk4, btn, prop, s.dark), computed(gtk4, idleBtn, prop), `button ${prop}, ${s.label}`);
                    }
                    assert.equal(computed(gtk4, btn, 'background', s.dark), 'none', s.label);
                    assert.equal(computed(gtk4, btn, 'box-shadow', s.dark), 'none', s.label);
                }
            });
        }
    }

    test('a 12 px circle on a 20 px button, 20 px apart', () => {
        const img = gtk4Path('GtkHeaderBar', 'close', STATES[0]);
        const btn = gtk4Path('GtkHeaderBar', 'close', STATES[0], false);
        assert.equal(computed(gtk4, img, 'min-width'), '12px');
        assert.equal(computed(gtk4, img, 'min-height'), '12px');
        assert.equal(computed(gtk4, img, 'padding'), '0');
        assert.equal(computed(gtk4, img, 'border-radius'), '50%');
        assert.equal(computed(gtk4, img, 'background-size'), '12px 12px');
        assert.equal(computed(gtk4, btn, 'min-width'), '12px');
        assert.equal(computed(gtk4, btn, 'padding'), '4px');
        assert.equal(computed(gtk4, btn, 'margin'), '0');
        assert.equal(computed(gtk4, btn.slice(0, -1), 'border-spacing'), '0');
    });

    test('other window controls (the app icon, a menu button) are left alone', () => {
        for (const cls of ['icon', 'appmenu']) {
            const p = gtk4Path('GtkHeaderBar', cls, STATES[2]);
            for (const prop of ['background-color', 'background-image', 'color', 'min-width'])
                assert.equal(computed(gtk4, p, prop), undefined, `${cls} ${prop}`);
        }
    });
});

// -- GTK 3 ----------------------------------------------------------------

const gtk3 = sheetOf('gtk-3.0');
const TITLEBARS: Record<string, (s: State) => Node[]> = {
    'GtkHeaderBar': s => [n('window', ['background', 'csd'], st(s)), n('headerbar', ['titlebar'], st(s))],
    'default decoration': s => [n('window', ['background', 'csd'], st(s)),
        n('headerbar', ['titlebar', 'default-decoration'], st(s))],
    'custom titlebar': s => [n('window', ['background', 'csd'], st(s)), n('box', ['titlebar'], st(s)),
        n('headerbar', [], st(s))],
    'header bar in content': s => [n('window', ['background'], st(s)), n('box', [], st(s)), n('headerbar', [], st(s))],
};
function gtk3Path(kind: string, b: string, s: State, image = false, node = 'button'): Node[] {
    const path = [...TITLEBARS[kind](s), n('box', ['left', 'horizontal'], st(s)),
        n(node, ['titlebutton', b], st(s, ...(s.over ? ['hover'] : []), ...(s.pressed ? ['active'] : [])))];
    return image ? [...path, n('image', [], st(s))] : path;
}

function expected3(b: Button, s: State) {
    const lit = s.over || !s.backdrop;
    const fill = s.over && s.pressed ? `mix(@${FILL[b]}, black, 0.15)` : lit ? `@${FILL[b]}` : '@efny_backdrop';
    const ring = s.over && s.pressed ? `mix(@${FILL[b]}_ring, black, 0.15)` : lit ? `@${FILL[b]}_ring` : '@efny_backdrop_ring';
    return {fill, ring: `inset 0 0 0 1px ${ring}`, glyph: s.over ? `url("${GLYPH[b]}")` : 'none'};
}

describe('GTK 3 states (glyphs per button)', () => {
    for (const kind of Object.keys(TITLEBARS)) {
        for (const b of BUTTONS) {
            test(`${kind}, ${b}: colour, ring and glyph in every state`, () => {
                for (const s of STATES) {
                    const p = gtk3Path(kind, b, s);
                    const want = expected3(b, s);
                    assert.equal(computed(gtk3, p, 'background-color'), want.fill, s.label);
                    assert.equal(computed(gtk3, p, 'box-shadow'), want.ring, s.label);
                    assert.equal(computed(gtk3, p, 'background-image'), want.glyph, s.label);
                }
            });

            test(`${kind}, ${b}: stock icon hidden and sizes fixed in every state`, () => {
                const idle = gtk3Path(kind, b, STATES[0]);
                const idleImg = gtk3Path(kind, b, STATES[0], true);
                for (const s of STATES) {
                    const btn = gtk3Path(kind, b, s);
                    const img = gtk3Path(kind, b, s, true);
                    assert.equal(computed(gtk3, img, 'color'), 'transparent', s.label);
                    assert.equal(computed(gtk3, img, '-gtk-icon-shadow'), 'none', s.label);
                    assert.equal(computed(gtk3, btn, 'color'), 'transparent', s.label);
                    for (const prop of ['min-width', 'min-height', 'padding', 'margin', 'border']) {
                        assert.equal(computed(gtk3, btn, prop), computed(gtk3, idle, prop), `button ${prop}, ${s.label}`);
                        assert.equal(computed(gtk3, img, prop), computed(gtk3, idleImg, prop), `image ${prop}, ${s.label}`);
                    }
                }
            });
        }
    }

    test('a 12 px circle in a 20 px button, 20 px apart across the 6 px box spacing', () => {
        const btn = gtk3Path('GtkHeaderBar', 'close', STATES[0]);
        const img = gtk3Path('GtkHeaderBar', 'close', STATES[0], true);
        assert.equal(computed(gtk3, btn, 'min-width'), '12px');
        assert.equal(computed(gtk3, btn, 'min-height'), '12px');
        assert.equal(computed(gtk3, btn, 'padding'), '0');
        assert.equal(computed(gtk3, btn, 'border'), '4px solid transparent');
        assert.equal(computed(gtk3, btn, 'margin'), '0 -3px');
        assert.equal(computed(gtk3, btn, 'background-clip'), 'padding-box');
        assert.equal(computed(gtk3, btn, 'background-size'), '12px 12px');
        assert.equal(computed(gtk3, img, 'margin'), '-2px');
    });

    test('the separator that shares the titlebutton class, and other buttons, are left alone', () => {
        const sep = gtk3Path('GtkHeaderBar', 'vertical', STATES[2], false, 'separator');
        const menu = gtk3Path('GtkHeaderBar', 'appmenu', STATES[2]);
        for (const prop of ['background-color', 'background-image', 'margin', 'border'])
            for (const p of [sep, menu]) assert.equal(computed(gtk3, p, prop), undefined, prop);
    });
});
