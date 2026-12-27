import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {existsSync, readdirSync} from 'node:fs';

import {SHIPPED_DIR, SHIPPED_FILES, TOOLKITS} from '../src/window-buttons/shipped.js';

const ROOT = `resources/${SHIPPED_DIR}`;

describe('shipped window-button files', () => {
    test('every toolkit has a list that starts with the stylesheet the import line names', () => {
        for (const t of TOOLKITS) {
            assert.equal(SHIPPED_FILES[t][0], 'window-buttons.css');
            assert.equal(new Set(SHIPPED_FILES[t]).size, SHIPPED_FILES[t].length);
            for (const name of SHIPPED_FILES[t]) assert.match(name, /^[A-Za-z0-9._-]+$/);
        }
    });

    for (const t of TOOLKITS) {
        test(`SHIPPED_FILES['${t}'] matches ${ROOT}/${t}/`, t2 => {
            if (!existsSync(ROOT)) {
                t2.skip(`${ROOT}/ does not exist yet (the CSS and glyphs are added separately)`);
                return;
            }
            const onDisk = readdirSync(`${ROOT}/${t}`).sort();
            assert.deepEqual(onDisk, [...SHIPPED_FILES[t]].sort());
        });
    }
});
