import assert from 'node:assert/strict';
import {test} from 'node:test';

import {BarActions, PATIENCE_MS as MENU_PATIENCE_MS, type ActionPorts} from '../src/menubar/actions.js';
import {average, same} from '../src/menubar/backdrop.js';
import {Cover, PATIENCE_MS} from '../src/menubar/cover.js';
import {MENUBAR_PROTOCOL} from '../src/menubar/protocol.js';
import type {Win} from '../src/snake-bridge/window-acts.js';
import {FakeTimers} from './program-fakes.js';

const decode = MENUBAR_PROTOCOL.decode;

test('takes what the bar may ask', () => {
    const act = (a: unknown) => decode({type: 'act', window: 7, act: a});
    assert.deepEqual(act({kind: 'quit-app'}), {type: 'act', window: 7, act: {kind: 'quit-app'}});
    assert.deepEqual(act({kind: 'workspace', index: 2}), {type: 'act', window: 7, act: {kind: 'workspace', index: 2}});
    assert.deepEqual(decode({type: 'leave-overview'}), {type: 'leave-overview'});
    assert.deepEqual(decode({type: 'keys', window: 7, keys: '<Primary>c'}), {type: 'keys', window: 7, keys: '<Primary>c'});
});

test('and nothing else', () => {
    const bad = [
        {}, {type: 'act'}, {type: 'act', window: 7}, {type: 'act', window: 7, act: null}, {type: 'act', window: 7, act: {kind: 'format-disk'}},
        {type: 'act', window: 7, act: {kind: 'workspace'}}, {type: 'act', window: 7, act: {kind: 'monitor', index: -1}},
        {type: 'act', window: 7, act: {kind: 'workspace', index: 1.5}}, {type: 'act', window: 0, act: {kind: 'quit-app'}},
        {type: 'act', window: '7', act: {kind: 'quit-app'}}, {type: 'act', act: {kind: 'quit-app'}}, {type: 'later', window: 7},
        {type: 'keys', window: 7, keys: ''}, {type: 'keys', window: 7, keys: 5}, {type: 'keys', window: 7, keys: 'x'.repeat(101)},
        {type: 'keys', keys: 'a'},
    ];
    for (const m of bad) assert.equal(decode(m), null, JSON.stringify(m));
});

test('a picture is one colour on the whole, whatever is between its rows', () => {
    // Two by two, with alpha, and two bytes that are no part of it per row.
    const bytes = new Uint8Array([0, 10, 20, 255, 100, 30, 20, 255, 9, 9, 200, 50, 20, 0, 100, 70, 20, 0, 9, 9]);
    assert.deepEqual(average({bytes, width: 2, height: 2, channels: 4, rowstride: 10}), {red: 100, green: 40, blue: 20});
    assert.deepEqual(average({bytes: new Uint8Array([1, 2, 3]), width: 1, height: 1, channels: 3, rowstride: 3}), {red: 1, green: 2, blue: 3});
});

test('of nothing, or less than it says, there is no colour', () => {
    assert.equal(average({bytes: new Uint8Array(), width: 0, height: 0, channels: 4, rowstride: 0}), null);
    assert.equal(average({bytes: new Uint8Array([1, 2, 3]), width: 2, height: 1, channels: 3, rowstride: 6}), null);
});

test('only another colour is another', () => {
    const c = {red: 1, green: 2, blue: 3};
    assert.ok(same(c, {...c}) && same(null, null));
    assert.ok(!same(c, {...c, blue: 4}) && !same(c, null) && !same(null, c));
});

function cover() {
    const timers = new FakeTimers();
    const said: boolean[] = [];
    return {timers, said, c: new Cover(timers, hidden => said.push(hidden))};
}

test('the panel is hidden only while the bar can be seen', () => {
    const {c, said} = cover();
    c.bar(false);
    assert.deepEqual(said, []);
    c.bar(true);
    c.bar(true);
    assert.deepEqual(said, [true]);
});

test('a bar that is soon back does not bring the panel', () => {
    const {c, said, timers} = cover();
    c.bar(true);
    c.bar(false);
    timers.pass(PATIENCE_MS - 1);
    c.bar(true);
    timers.pass(PATIENCE_MS * 2);
    assert.deepEqual(said, [true]);
    c.bar(false);
    timers.pass(PATIENCE_MS);
    assert.deepEqual(said, [true, false]);
});

test('stopping brings it at once, and leaves nothing waiting', () => {
    const {c, said, timers} = cover();
    c.bar(true);
    c.bar(false);
    c.stop();
    assert.deepEqual(said, [true, false]);
    assert.equal(timers.waiting, 0);
});

function actions() {
    const timers = new FakeTimers();
    const done: string[] = [];
    const win = (id: number) => ({get_id: () => id, minimize: () => done.push(`minimize ${id}`)}) as unknown as Win;
    const windows = [win(7), win(8), win(9)];
    const state = {menu: false, focused: 7};
    const ports: ActionPorts = {
        timers, menuOpen: () => state.menu, focused: () => state.focused,
        window: id => windows.find(w => w.get_id() === id) ?? null,
        siblings: () => windows.slice(0, 2),
        env: {} as ActionPorts['env'],
        press: keys => done.push(keys), log: kind => done.push(`LOG ${kind}`),
    };
    return {timers, done, state, a: new BarActions(ports)};
}

test('acts on the window it was asked for, whatever has the focus', () => {
    const {a, done, state} = actions();
    state.focused = 9;
    a.run({type: 'act', window: 7, act: {kind: 'minimize'}});
    a.run({type: 'act', window: 8, act: {kind: 'hide-app'}});
    a.run({type: 'act', window: 99, act: {kind: 'quit-app'}});
    assert.deepEqual(done, ['minimize 7', 'minimize 7', 'minimize 8', 'LOG window-gone']);
});

test('keys are pressed only in their window, once the menu is gone', () => {
    const {a, done, state, timers} = actions();
    state.menu = true;
    a.run({type: 'keys', window: 7, keys: '<Primary>c'});
    timers.pass(200);
    assert.deepEqual(done, []);
    state.menu = false;
    timers.pass(50);
    assert.deepEqual(done, ['<Primary>c']);
    state.focused = 8;
    a.run({type: 'keys', window: 7, keys: '<Primary>v'});
    assert.deepEqual(done, ['<Primary>c', 'LOG focus-moved']);
});

test('a menu that never closes, or a host that stops, drops what waits', () => {
    const {a, done, state, timers} = actions();
    state.menu = true;
    a.run({type: 'keys', window: 7, keys: 'a'});
    timers.pass(MENU_PATIENCE_MS + 100);
    assert.deepEqual(done, ['LOG menu-stays']);
    a.run({type: 'keys', window: 7, keys: 'a'});
    a.stop();
    state.menu = false;
    timers.pass(5000);
    assert.equal(done.length, 1);
});
