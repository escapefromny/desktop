// The host's line splitter: lines across chunks, the cap, a line too long
// dropped without being held, an unfinished last line, and what holding
// one costs however it comes (R1H-02).

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {LineSplitter, type Piece} from '../src/program/lines.js';
import {MAX_LINE_BYTES} from '../src/dock/protocol.js';

const enc = (s: string) => new TextEncoder().encode(s);
const show = (pieces: Piece[]) => pieces.map(p => p.kind === 'line' ? new TextDecoder().decode(p.bytes) : '<too-long>');

function feed(s: LineSplitter, chunks: string[]): string[] {
    return chunks.flatMap(c => show(s.push(enc(c))));
}

describe('dock protocol: splitting lines', () => {
    test('lines, empty lines and CRLF; an unfinished last line waits', () => {
        const s = new LineSplitter(MAX_LINE_BYTES);
        assert.deepEqual(feed(s, ['a\n\nbc\r\nlast']), ['a', '', 'bc\r']);
        assert.equal(s.held, 4);
        s.reset();
        assert.equal(s.held, 0);
        assert.deepEqual(feed(s, ['\n']), ['']);
    });

    test('lines may cross chunks, a byte at a time', () => {
        const s = new LineSplitter(100);
        const text = '{"type":"close"}\n{}\n';
        assert.deepEqual(feed(s, [...text]), ['{"type":"close"}', '{}']);
        assert.deepEqual(feed(new LineSplitter(100), ['{"ty', 'pe":', '"close"}\n{', '}\n']), ['{"type":"close"}', '{}']);
    });

    test('a line at the cap is kept; one over is dropped whole', () => {
        const s = new LineSplitter(5);
        assert.deepEqual(feed(s, ['12345\n', '123456\n', '1234567890', '12345\nok\n']), ['12345', '<too-long>', '<too-long>', 'ok']);
        assert.deepEqual(feed(s, ['123', '45\n', '123', '456\n']), ['12345', '<too-long>']);
    });

    test('a line too long is not held, however it comes', () => {
        const s = new LineSplitter(8);
        for (let i = 0; i < 10_000; i++) {
            assert.deepEqual(s.push(enc('x')), []);
            assert.ok(s.held <= 8, `held ${s.held}`);
        }
        assert.deepEqual(feed(s, ['\nafter\n']), ['<too-long>', 'after']);
        s.push(new Uint8Array(1 << 20).fill(0x61));
        assert.equal(s.held, 0);
    });

    test('a long unfinished line at the end is just dropped', () => {
        const s = new LineSplitter(5);
        assert.deepEqual(feed(s, ['ok\n', '1234567890']), ['ok']);
        s.reset();
        assert.deepEqual(feed(s, ['next\n']), ['next']);
    });

    test('pieces are copies: the chunk may be reused', () => {
        const s = new LineSplitter(MAX_LINE_BYTES);
        const chunk = enc('ab\ncd');
        const [first] = s.push(chunk);
        chunk.fill(0x7a);
        const [second] = s.push(enc('\n'));
        assert.deepEqual(show([first, second]), ['ab', 'cd']);
    });

    test('the default cap is the protocol\'s', () => {
        const s = new LineSplitter(MAX_LINE_BYTES);
        assert.equal(s.max, MAX_LINE_BYTES);
        const at = new Uint8Array(MAX_LINE_BYTES + 1).fill(0x78);
        at[MAX_LINE_BYTES] = 0x0a;
        const [p] = s.push(at);
        assert.ok(p.kind === 'line' && p.bytes.length === MAX_LINE_BYTES);
        const over = new Uint8Array(MAX_LINE_BYTES + 2).fill(0x79);
        over[MAX_LINE_BYTES + 1] = 0x0a;
        assert.deepEqual(show(s.push(over)), ['<too-long>']);
    });

    test('a line coming a byte at a time is held in one buffer, at most twice its size and never past the cap', () => {
        const max = 5000;
        const s = new LineSplitter(max);
        for (let i = 1; i <= max; i++) {
            assert.deepEqual(s.push(enc('x')), []);
            assert.equal(s.held, i);
            assert.ok(s.capacity <= Math.max(2 * i, 256) && s.capacity <= max, `${i} held in ${s.capacity}`);
        }
        assert.equal(s.capacity, max, 'the last doubling stops at the cap');
        const [p] = s.push(enc('\n'));
        assert.ok(p.kind === 'line' && p.bytes.length === max && p.bytes.every(b => b === 0x78));
        assert.equal(s.capacity, 0, 'nothing held after the line');
    });

    test('whole lines in one chunk hold nothing; a too-long line lets its buffer go', () => {
        const s = new LineSplitter(8);
        assert.deepEqual(feed(s, ['ab\ncd\n']), ['ab', 'cd']);
        assert.equal(s.capacity, 0);
        s.push(enc('1234567'));
        assert.ok(s.capacity > 0);
        s.push(enc('89'));
        assert.equal(s.capacity, 0, 'skipping holds nothing');
        assert.deepEqual(feed(s, ['\nok\n']), ['<too-long>', 'ok']);
    });

    test('a line finished across chunks is copied out whole', () => {
        const s = new LineSplitter(MAX_LINE_BYTES);
        const parts = ['{"type":', '"close"', '}\n'].map(enc);
        const pieces = parts.flatMap(c => s.push(c));
        for (const c of parts) c.fill(0x7a);
        assert.deepEqual(show(pieces), ['{"type":"close"}']);
    });
});
