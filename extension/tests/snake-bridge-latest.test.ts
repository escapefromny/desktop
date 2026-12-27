// S1-8: a FocusChanged reply acts only if no later FocusChanged was sent
// since, whatever order the replies arrive in.

import assert from 'node:assert/strict';
import {describe, test} from 'node:test';

import {Latest} from '../src/snake-bridge/latest.js';

function deferred(): {promise: Promise<string>; resolve: (v: string) => void; reject: (e: Error) => void} {
    let resolve!: (v: string) => void;
    let reject!: (e: Error) => void;
    const promise = new Promise<string>((res, rej) => {
        resolve = res;
        reject = rej;
    });
    return {promise, resolve, reject};
}

function runCall(calls: Latest, reply: Promise<string>, out: string[]): Promise<void> {
    return calls.run(
        () => reply,
        r => out.push(r),
        () => out.push('error'),
        () => out.push('stale'),
    );
}

describe('Latest', () => {
    test('the newest ticket is current, every earlier one stale', () => {
        const calls = new Latest();
        const a = calls.next();
        assert.ok(calls.isCurrent(a));
        const b = calls.next();
        assert.ok(calls.isCurrent(b));
        assert.ok(!calls.isCurrent(a));
        const c = calls.next();
        assert.ok(!calls.isCurrent(a));
        assert.ok(!calls.isCurrent(b));
        assert.ok(calls.isCurrent(c));
    });

    test('tickets are never reused', () => {
        const calls = new Latest();
        const seen = new Set<number>();
        for (let i = 0; i < 100; i++) {
            const t = calls.next();
            assert.ok(!seen.has(t));
            seen.add(t);
            if (i % 3 === 0) calls.invalidate();
        }
    });

    test('invalidate makes the pending ticket stale without a new call', () => {
        const calls = new Latest();
        const a = calls.next();
        calls.invalidate();
        assert.ok(!calls.isCurrent(a));
        const b = calls.next();
        assert.ok(calls.isCurrent(b));
    });

    test('a slow reply arriving after a later one is dropped', async () => {
        const calls = new Latest();
        const out: string[] = [];
        const slow = deferred();
        const other = deferred();
        const first = runCall(calls, slow.promise, out);
        const second = runCall(calls, other.promise, out);
        other.resolve('Other');
        await second;
        slow.resolve('Slow');
        await first;
        assert.deepEqual(out, ['Other', 'stale']);
    });

    test('a stale failure is dropped too', async () => {
        const calls = new Latest();
        const out: string[] = [];
        const slow = deferred();
        const other = deferred();
        const first = runCall(calls, slow.promise, out);
        const second = runCall(calls, other.promise, out);
        other.resolve('Other');
        await second;
        slow.reject(new Error('timed out'));
        await first;
        assert.deepEqual(out, ['Other', 'stale']);
    });

    test('replies and failures after invalidate are dropped', async () => {
        const calls = new Latest();
        const out: string[] = [];
        const ok = deferred();
        const bad = deferred();
        const p = runCall(calls, ok.promise, out);
        calls.invalidate();
        ok.resolve('Slow');
        await p;
        const q = runCall(calls, bad.promise, out);
        calls.invalidate();
        bad.reject(new Error('timed out'));
        await q;
        assert.deepEqual(out, ['stale', 'stale']);
    });

    test('the ticket is taken before the call is made', async () => {
        const calls = new Latest();
        const out: string[] = [];
        const slow = deferred();
        const other = deferred();
        let second: Promise<void> | undefined;
        const first = calls.run(
            () => {
                second = runCall(calls, other.promise, out);
                return slow.promise;
            },
            r => out.push(r),
            () => out.push('error'),
            () => out.push('stale'),
        );
        slow.resolve('Slow');
        await first;
        other.resolve('Other');
        await second;
        assert.deepEqual(out, ['stale', 'Other']);
    });

    test('a current reply whose handler throws goes to onError', async () => {
        const calls = new Latest();
        const out: string[] = [];
        await calls.run(
            () => Promise.resolve('not json'),
            () => {
                throw new SyntaxError('bad reply');
            },
            e => out.push(`error:${(e as Error).message}`),
            () => out.push('stale'),
        );
        assert.deepEqual(out, ['error:bad reply']);
    });

    test('without onStale a stale outcome is dropped silently', async () => {
        const calls = new Latest();
        const out: string[] = [];
        const ok = deferred();
        const bad = deferred();
        const a = calls.run(() => ok.promise, r => out.push(r), () => out.push('error'));
        const b = calls.run(() => bad.promise, r => out.push(r), () => out.push('error'));
        calls.invalidate();
        ok.resolve('A');
        bad.reject(new Error('B'));
        await Promise.all([a, b]);
        assert.deepEqual(out, []);
    });
});
