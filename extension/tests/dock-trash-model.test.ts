import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import type {TrashFs} from '../src/dock/trash-model.js';
import {anyInTrash, emptyTrash, TrashState, trashIconName} from '../src/dock/trash-model.js';

/** An in-memory tree of paths. Directories end in '/'. */
class FakeFs implements TrashFs<string> {
    readonly entries = new Set<string>();
    /** Paths whose delete always fails, and whose listing fails. */
    readonly stuck = new Set<string>();
    readonly unlistable = new Set<string>();
    /** Like GVfs's trash:///: a directory under these roots is deleted with its contents at once. */
    readonly recursiveRoots = new Set<string>();
    readonly calls: string[] = [];

    constructor(paths: string[]) {
        for (const p of paths) this.entries.add(p);
    }

    async children(dir: string) {
        this.calls.push(`list ${dir}`);
        if (this.unlistable.has(dir)) throw new Error(`cannot list ${dir}`);
        const base = dir.endsWith('/') ? dir : `${dir}/`;
        return [...this.entries]
            .filter(p => p.startsWith(base) && p !== base && !p.slice(base.length).replace(/\/$/, '').includes('/'))
            .sort()
            .map(p => ({file: p, directory: p.endsWith('/')}));
    }

    async remove(file: string) {
        this.calls.push(`rm ${file}`);
        if (this.stuck.has(file)) throw new Error(`cannot delete ${file}`);
        const inside = [...this.entries].filter(p => p !== file && p.startsWith(file.endsWith('/') ? file : `${file}/`));
        const recursive = [...this.recursiveRoots].some(r => file.startsWith(r) && file.slice(r.length).split('/').filter(Boolean).length === 1);
        if (inside.length > 0 && !recursive) throw new Error(`not empty: ${file}`);
        for (const p of inside) this.entries.delete(p);
        this.entries.delete(file);
    }

    async hasAny(dir: string) {
        return (await this.children(dir)).length > 0;
    }
}

describe('dock trash: emptying', () => {
    test('deletes files and nested directories, children before their directory', async () => {
        const fs = new FakeFs(['/t/files/', '/t/files/a', '/t/files/d/', '/t/files/d/b', '/t/files/d/e/', '/t/files/d/e/c',
            '/t/info/', '/t/info/a.trashinfo', '/t/info/d.trashinfo']);
        const r = await emptyTrash(fs, ['/t/files/', '/t/info/']);
        assert.deepEqual([...fs.entries].sort(), ['/t/files/', '/t/info/']);
        assert.equal(r.removed, 7);
        assert.equal(r.failed, 0);
        assert.equal(r.firstError, null);
        // d was tried, refused (not empty), emptied, then deleted.
        const order = fs.calls.filter(c => c.startsWith('rm /t/files/d'));
        assert.deepEqual(order, ['rm /t/files/d/', 'rm /t/files/d/b', 'rm /t/files/d/e/', 'rm /t/files/d/e/c', 'rm /t/files/d/e/', 'rm /t/files/d/']);
    });

    test('a trash that deletes top-level directories whole (GVfs) is emptied without descending', async () => {
        const fs = new FakeFs(['/trash/', '/trash/a', '/trash/d/', '/trash/d/b']);
        fs.recursiveRoots.add('/trash/');
        const r = await emptyTrash(fs, ['/trash/']);
        assert.deepEqual([...fs.entries], ['/trash/']);
        assert.equal(r.removed, 2);
        assert.ok(!fs.calls.includes('list /trash/d/'));
    });

    test('an entry that cannot be deleted is counted and the rest still go', async () => {
        const fs = new FakeFs(['/t/', '/t/a', '/t/b', '/t/c']);
        fs.stuck.add('/t/b');
        const r = await emptyTrash(fs, ['/t/']);
        assert.deepEqual([...fs.entries].sort(), ['/t/', '/t/b']);
        assert.equal(r.removed, 2);
        assert.equal(r.failed, 1);
        assert.match(String(r.firstError), /cannot delete \/t\/b/);
    });

    test('a stuck file inside a directory leaves that directory, counted once each', async () => {
        const fs = new FakeFs(['/t/', '/t/d/', '/t/d/x', '/t/d/y']);
        fs.stuck.add('/t/d/x');
        const r = await emptyTrash(fs, ['/t/']);
        assert.deepEqual([...fs.entries].sort(), ['/t/', '/t/d/', '/t/d/x']);
        assert.equal(r.removed, 1);
        assert.equal(r.failed, 2);
    });

    // A symlink to a directory is listed as a non-directory (NOFOLLOW_SYMLINKS).
    // When its delete fails, the walk must not list it: listing would follow
    // the link out of the Trash and delete what it points at. Here the link
    // is modelled as a non-directory entry whose path has children (the
    // target's contents as seen through the link).
    test('a non-directory whose delete fails is never listed (a symlink is not followed)', async () => {
        const fs = new FakeFs(['/t/', '/t/link', '/t/link/victim', '/t/link/inner/', '/t/link/inner/w']);
        fs.stuck.add('/t/link');
        const r = await emptyTrash(fs, ['/t/']);
        assert.ok(!fs.calls.some(c => c.startsWith('list /t/link')), fs.calls.join(', '));
        assert.ok(fs.entries.has('/t/link/victim') && fs.entries.has('/t/link/inner/w'));
        assert.equal(r.failed, 1);
        assert.equal(r.removed, 0);
    });

    test('a symlink inside an undeletable directory is counted once and not followed', async () => {
        // ro/ is read-only: neither it nor the link in it can be deleted.
        const fs = new FakeFs(['/t/', '/t/ro/', '/t/ro/l', '/t/ro/l/victim', '/t/plain/', '/t/plain/x']);
        fs.stuck.add('/t/ro/');
        fs.stuck.add('/t/ro/l');
        const r = await emptyTrash(fs, ['/t/']);
        assert.ok(fs.calls.includes('list /t/ro/'));
        assert.ok(!fs.calls.some(c => c.startsWith('list /t/ro/l')), fs.calls.join(', '));
        assert.ok(fs.entries.has('/t/ro/l/victim'));
        assert.deepEqual(fs.calls.filter(c => c === 'rm /t/ro/l'), ['rm /t/ro/l']);
        assert.deepEqual([...fs.entries].sort(), ['/t/', '/t/ro/', '/t/ro/l', '/t/ro/l/victim']);
        assert.equal(r.failed, 2);
        assert.equal(r.removed, 2);
    });

    test('a root that cannot be listed is a failure, and the other roots are still emptied', async () => {
        const fs = new FakeFs(['/a/', '/b/', '/b/f']);
        fs.unlistable.add('/a/');
        const r = await emptyTrash(fs, ['/a/', '/b/']);
        assert.deepEqual([...fs.entries].sort(), ['/a/', '/b/']);
        assert.equal(r.failed, 1);
        assert.equal(r.removed, 1);
    });

    test('an empty trash, or no roots, does nothing', async () => {
        const fs = new FakeFs(['/t/']);
        assert.deepEqual(await emptyTrash(fs, ['/t/']), {removed: 0, failed: 0, firstError: null});
        assert.deepEqual(await emptyTrash(fs, []), {removed: 0, failed: 0, firstError: null});
    });
});

describe('dock trash: full or empty', () => {
    test('the icon follows the state', () => {
        assert.equal(trashIconName(true), 'user-trash-full');
        assert.equal(trashIconName(false), 'user-trash');
    });

    test('any entry in any root makes it full; unreadable roots count as empty', async () => {
        const fs = new FakeFs(['/a/', '/b/', '/b/x']);
        assert.equal(await anyInTrash(fs, ['/a/', '/b/']), true);
        assert.equal(await anyInTrash(fs, ['/a/']), false);
        fs.unlistable.add('/b/');
        assert.equal(await anyInTrash(fs, ['/a/', '/b/']), false);
        assert.equal(await anyInTrash(fs, []), false);
    });

    test('state reports only flips', async () => {
        const seen: boolean[] = [];
        const s = new TrashState(f => seen.push(f));
        await s.refresh(async () => false);
        await s.refresh(async () => true);
        await s.refresh(async () => true);
        await s.refresh(async () => false);
        assert.deepEqual(seen, [true, false]);
        assert.equal(s.full, false);
    });

    test('a failing check counts as empty', async () => {
        const seen: boolean[] = [];
        const s = new TrashState(f => seen.push(f));
        await s.refresh(async () => true);
        await s.refresh(async () => {
            throw new Error('gone');
        });
        assert.deepEqual(seen, [true, false]);
    });

    test('of overlapping checks only the newest counts', async () => {
        const seen: boolean[] = [];
        const s = new TrashState(f => seen.push(f));
        let releaseOld!: (v: boolean) => void;
        const old = s.refresh(() => new Promise<boolean>(r => {
            releaseOld = r;
        }));
        const fresh = s.refresh(async () => true);
        await fresh;
        releaseOld(false);
        await old;
        assert.deepEqual(seen, [true]);
        assert.equal(s.full, true);
    });

    test('after stop nothing is reported, even from a check already running', async () => {
        const seen: boolean[] = [];
        const s = new TrashState(f => seen.push(f));
        let release!: (v: boolean) => void;
        const running = s.refresh(() => new Promise<boolean>(r => {
            release = r;
        }));
        s.stop();
        release(true);
        await running;
        await s.refresh(async () => true);
        assert.deepEqual(seen, []);
    });
});
