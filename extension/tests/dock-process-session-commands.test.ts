// The ceiling on what a program makes the shell do (R2H-04): of the messages
// the host carries out on the shell, at most MAX_COMMANDS_PER_SECOND a
// second are, the rest dropped and logged once; FLOOD_SECONDS of them
// running over is a death, as for the other budgets. The others (a menu
// asked for, a folder entered) and `pong` count only against the message
// budget.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import type {MenuCommand} from '../src/dock/protocol-page.js';
import {encodeProgram, PROGRAM_TYPES, type ProgramMessage} from '../src/dock/protocol-program.js';
import {
    FLOOD_SECONDS, MAX_COMMANDS_PER_SECOND, MAX_MESSAGES_PER_SECOND, SHELL_COMMANDS,
} from '../src/dock/session-parts.js';
import {bytes, HELLO} from './dock-process-host-fakes.js';
import {setup} from './dock-process-session-setup.js';

const SAMPLES: Record<string, ProgramMessage> = {
    'click': {type: 'click', key: 'app:a'},
    'drop-files': {type: 'drop-files', key: 'app:a', files: ['/home/u/a']},
    'command': {type: 'command', key: 'app:a', command: {kind: 'activate-window', window: 7} as unknown as MenuCommand},
    'open-item': {type: 'open-item', key: 'stack:/d', id: 'file:///d/a'},
    'show-folder': {type: 'show-folder', uri: 'file:///d'},
    'show-apps': {type: 'show-apps'},
    'arrange': {type: 'arrange', key: 'app:a', before: null},
    'remove': {type: 'remove', key: 'app:a'},
    'ask-menu': {type: 'ask-menu', key: 'app:a'},
    'enter-folder': {type: 'enter-folder', key: 'stack:/d', uri: 'file:///d/sub', title: 'sub'},
};

function line(m: ProgramMessage): string {
    const e = encodeProgram(m);
    assert.ok(e.ok);
    return `${e.line}\n`;
}

const DEATH = `it sent more than ${MAX_COMMANDS_PER_SECOND} commands for the shell a second in ${FLOOD_SECONDS} seconds in a row`;

/** A running session fed `n` of `m` in one chunk at the current time. */
function running() {
    const s = setup();
    s.session.feed(bytes(HELLO));
    return {...s, send: (m: ProgramMessage, n: number) => s.session.feed(bytes(line(m).repeat(n)))};
}

describe('dock host: the command ceiling', () => {
    test('the constants: 20 a second, well under the message budget', () => {
        assert.equal(MAX_COMMANDS_PER_SECOND, 20);
        assert.ok(MAX_COMMANDS_PER_SECOND < MAX_MESSAGES_PER_SECOND);
    });

    test('exactly the messages the host carries out on the shell count', () => {
        assert.deepEqual([...SHELL_COMMANDS].sort(), ['arrange', 'click', 'command', 'drop-files', 'open-item', 'remove', 'show-apps', 'show-folder']);
        for (const t of ['hello', 'pong', 'ask-menu', 'enter-folder', 'shape'] as const) assert.ok(!SHELL_COMMANDS.has(t), t);
        for (const t of SHELL_COMMANDS) assert.ok(PROGRAM_TYPES.includes(t), t);
    });

    test('20 in a second are carried out; the 21st on is dropped, logged once, and is no death', () => {
        const {send, messages, lines, session} = running();
        send(SAMPLES['show-apps'], MAX_COMMANDS_PER_SECOND);
        assert.equal(messages.length, MAX_COMMANDS_PER_SECOND);
        send(SAMPLES['show-apps'], 50);
        assert.equal(messages.length, MAX_COMMANDS_PER_SECOND);
        assert.equal(session.verdict, null);
        assert.deepEqual(lines.filter(l => l.includes('commands for the shell in a second')), [
            `[escapefromny] dock process: more than ${MAX_COMMANDS_PER_SECOND} commands for the shell in a second: the rest are dropped`,
        ]);
    });

    test('exactly 20 every second, for 10 s: all carried out, alive', () => {
        const {send, messages, clock, session} = running();
        for (let s = 0; s < 10; s++) {
            send(SAMPLES['click'], MAX_COMMANDS_PER_SECOND);
            clock.advance(1000);
        }
        assert.equal(session.verdict, null);
        assert.equal(messages.length, 10 * MAX_COMMANDS_PER_SECOND);
    });

    for (const type of SHELL_COMMANDS) {
        test(`${type}: 21 a second in 2 seconds in a row is a death at the second's 21st, nothing past it carried out`, () => {
            const {send, messages, clock, session, wire} = running();
            send(SAMPLES[type], MAX_COMMANDS_PER_SECOND + 1);
            assert.equal(session.verdict, null, 'one second over: dropped only');
            clock.advance(1000);
            send(SAMPLES[type], MAX_COMMANDS_PER_SECOND);
            assert.equal(session.verdict, null, 'the second second at the limit: not yet');
            send(SAMPLES[type], 1);
            assert.deepEqual(session.verdict, {kind: 'death', reason: DEATH});
            assert.equal(wire.kills, 1);
            assert.equal(messages.length, 2 * MAX_COMMANDS_PER_SECOND);
        });
    }

    test('21, 20, 21 a second: the second at the limit starts the count again', () => {
        const {send, clock, session} = running();
        send(SAMPLES['click'], 21);
        clock.advance(1000);
        send(SAMPLES['click'], 20);
        clock.advance(1000);
        send(SAMPLES['click'], 21);
        assert.equal(session.verdict, null);
    });

    test('menus asked for and folders entered at the message budget: carried out, never a command flood', () => {
        const {send, messages, clock, session} = running();
        for (let s = 0; s < 4; s++) {
            send(SAMPLES['ask-menu'], 50);
            send(SAMPLES['enter-folder'], 50);
            clock.advance(1000);
        }
        assert.equal(session.verdict, null);
        assert.equal(messages.length, 400);
    });

    test('a command flood mixed across types counts them together', () => {
        const {send, clock, session} = running();
        for (const t of ['click', 'show-apps', 'open-item']) send(SAMPLES[t], 7);
        clock.advance(1000);
        for (const t of ['command', 'drop-files', 'show-folder']) send(SAMPLES[t], 7);
        assert.deepEqual(session.verdict, {kind: 'death', reason: DEATH});
    });

    test('commands dropped by the message budget are not counted as commands', () => {
        const {send, messages, clock, session} = running();
        send(SAMPLES['ask-menu'], MAX_MESSAGES_PER_SECOND);
        send(SAMPLES['click'], 30);
        assert.equal(messages.length, MAX_MESSAGES_PER_SECOND, 'the clicks are past the message budget');
        clock.advance(1000);
        send(SAMPLES['click'], MAX_COMMANDS_PER_SECOND + 1);
        assert.equal(session.verdict, null, 'the first second had no command in it: one window over, not two');
    });
});
