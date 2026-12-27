// The host's log: once per class, and the guard every shell-called handler
// goes through (R1H-06), so a handler that throws on every pointer motion
// logs one line and never throws into the shell.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {LogOnce} from '../src/program/log-once.js';
import {LOG_PREFIX} from './dock-process-host-fakes.js';

describe('dock host: the log', () => {
    test('the first of each class is logged, the rest counted', () => {
        const lines: string[] = [];
        const log = new LogOnce(l => lines.push(l), LOG_PREFIX);
        assert.equal(log.once('a', 'one'), true);
        assert.equal(log.once('a', () => 'two'), false);
        assert.equal(log.once('b', () => 'three'), true);
        assert.deepEqual(lines, [`${LOG_PREFIX} one`, `${LOG_PREFIX} three`]);
        assert.equal(log.count('a'), 2);
    });

    test('a guarded handler passes its arguments and result through', () => {
        const lines: string[] = [];
        const log = new LogOnce(l => lines.push(l), LOG_PREFIX);
        const add = log.guard('k', 'adding', (a: number, b: number) => a + b, -1);
        assert.equal(add(2, 3), 5);
        const calls: string[] = [];
        log.guard('k', 'noting', (s: string) => {
            calls.push(s);
        })('x');
        assert.deepEqual(calls, ['x']);
        assert.deepEqual(lines, [], 'nothing logged');
        assert.equal(log.count('k'), 0);
    });

    test('a guarded handler that throws: logged once, never thrown, its stand-in result returned', () => {
        const lines: string[] = [];
        const log = new LogOnce(l => lines.push(l), LOG_PREFIX);
        const handler = log.guard('drag:over', 'following a drag', (): number => {
            throw new Error('boom');
        }, 7);
        for (let i = 0; i < 1000; i++) assert.equal(handler(), 7);
        assert.deepEqual(lines, [`${LOG_PREFIX} following a drag failed: Error: boom`]);
        assert.equal(log.count('drag:over'), 1000);
        const quiet = log.guard('motion', 'following the pointer', () => {
            throw new Error('again');
        });
        assert.equal(quiet(), undefined);
        assert.equal(lines.length, 2);
    });
});
