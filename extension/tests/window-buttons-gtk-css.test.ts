import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {
    firstEol, hasImport, IMPORT_LINE, insertImport, isEmptyCss, removeImport, splitLines,
} from '../src/window-buttons/gtk-css.js';

const L = IMPORT_LINE;
const BOM = '﻿';

describe('the import line', () => {
    test('is exactly the documented line', () => {
        assert.equal(L, '@import url("escapefromny/window-buttons.css"); /* escapefromny:window-buttons */');
    });
});

describe('splitLines', () => {
    test('keeps each line\'s own ending, and a last line without one', () => {
        assert.deepEqual(splitLines('a\r\nb\nc\rd'), [
            {text: 'a', eol: '\r\n'}, {text: 'b', eol: '\n'}, {text: 'c', eol: '\r'}, {text: 'd', eol: ''},
        ]);
        assert.deepEqual(splitLines(''), []);
        assert.deepEqual(splitLines('\n'), [{text: '', eol: '\n'}]);
    });

    test('firstEol is the first ending, or \\n', () => {
        assert.equal(firstEol('a\r\nb\n'), '\r\n');
        assert.equal(firstEol('a\nb\r\n'), '\n');
        assert.equal(firstEol('abc'), '\n');
    });
});

describe('insertImport', () => {
    test('a missing file becomes the line and \\n', () => {
        assert.deepEqual(insertImport(null), {text: L + '\n', changed: true});
    });

    test('an empty file gets the line and \\n', () => {
        assert.deepEqual(insertImport(''), {text: L + '\n', changed: true});
    });

    test('goes first, before the user\'s rules', () => {
        assert.equal(insertImport('window { color: red; }\n').text, `${L}\nwindow { color: red; }\n`);
    });

    test('uses the file\'s CRLF endings', () => {
        assert.equal(insertImport('a {}\r\nb {}\r\n').text, `${L}\r\na {}\r\nb {}\r\n`);
    });

    test('mixed endings: uses the first one and changes no other', () => {
        assert.equal(insertImport('a {}\r\nb {}\nc {}\r').text, `${L}\r\na {}\r\nb {}\nc {}\r`);
    });

    test('a file without a trailing newline keeps lacking one', () => {
        assert.equal(insertImport('a {}').text, `${L}\na {}`);
        assert.equal(insertImport('a {}\r\nb {}').text, `${L}\r\na {}\r\nb {}`);
    });

    test('goes after a BOM', () => {
        assert.equal(insertImport(`${BOM}a {}\n`).text, `${BOM}${L}\na {}\n`);
        assert.equal(insertImport(BOM).text, `${BOM}${L}\n`);
    });

    for (const [where, text] of [
        ['top', `${L}\na {}\n`],
        ['middle', `a {}\n${L}\nb {}\n`],
        ['bottom without newline', `a {}\n${L}`],
        ['after a BOM', `${BOM}${L}\r\na {}\r\n`],
        ['twice', `${L}\na {}\n${L}\n`],
    ]) {
        test(`a file that already has the line (${where}) is left byte for byte`, () => {
            assert.deepEqual(insertImport(text), {text, changed: false});
        });
    }

    test('a near-miss line does not count as present', () => {
        assert.equal(hasImport(` ${L}\n`), false);
        assert.equal(hasImport(`${L} \n`), false);
        assert.equal(hasImport('@import url("escapefromny/window-buttons.css");\n'), false);
        assert.equal(insertImport(`${L} \n`).text, `${L}\n${L} \n`);
    });
});

describe('removeImport', () => {
    test('undoes insertImport exactly', () => {
        for (const original of ['', 'a {}\n', 'a {}', 'a {}\r\nb {}\r\n', 'a {}\r\nb {}\nc', `${BOM}x {}\n`, BOM, '\n\n']) {
            assert.equal(removeImport(insertImport(original).text).text, original, JSON.stringify(original));
        }
    });

    test('takes the line out wherever the user moved it, with its ending only', () => {
        assert.deepEqual(removeImport(`a {}\r\n${L}\r\nb {}`), {text: 'a {}\r\nb {}', changed: true});
    });

    test('removes every copy', () => {
        assert.equal(removeImport(`${L}\na {}\n${L}\r\nb {}\n${L}`).text, 'a {}\nb {}\n');
    });

    test('keeps everything the user added around it', () => {
        const edited = `/* mine */\r\n${L}\n  \nwindow { color: red; }\n${L} /* not ours */\n`;
        assert.equal(removeImport(edited).text, `/* mine */\r\n  \nwindow { color: red; }\n${L} /* not ours */\n`);
    });

    test('keeps a BOM when the line after it goes', () => {
        assert.equal(removeImport(`${BOM}${L}\n`).text, BOM);
        assert.equal(removeImport(`${BOM}${L}\r\na {}`).text, `${BOM}a {}`);
    });

    test('a file without the line is unchanged', () => {
        assert.deepEqual(removeImport('a {}\n'), {text: 'a {}\n', changed: false});
        assert.deepEqual(removeImport(''), {text: '', changed: false});
    });
});

describe('isEmptyCss', () => {
    test('nothing or only a BOM is empty; anything else is not', () => {
        assert.equal(isEmptyCss(''), true);
        assert.equal(isEmptyCss(BOM), true);
        assert.equal(isEmptyCss('\n'), false);
        assert.equal(isEmptyCss(' '), false);
        assert.equal(isEmptyCss(`${BOM}\n`), false);
    });
});
