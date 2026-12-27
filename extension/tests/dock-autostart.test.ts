import {describe, test} from 'node:test';
import assert from 'node:assert/strict';

import {autostartCopy, autostartEnabled, autostartPath, autostartSwitchedOff, autostartToggle, mainValue} from '../src/dock/autostart.js';

const APP = `[Desktop Entry]
Type=Application
Name=Files
Name[de]=Dateien
Exec=nautilus --new-window %U
Actions=new-window;

[Desktop Action new-window]
Name=New Window
Exec=nautilus --new-window
Hidden=true
`;

describe('dock Open at Login: the file', () => {
    test('lives in <config>/autostart under the app id', () => {
        assert.equal(autostartPath('/home/u/.config', 'org.gnome.Nautilus.desktop'), '/home/u/.config/autostart/org.gnome.Nautilus.desktop');
        assert.equal(autostartPath('/home/u/.config/', 'a.desktop'), '/home/u/.config/autostart/a.desktop');
    });

    test('no path for ids that are not plain desktop file names', () => {
        for (const id of ['window:3', 'a/b.desktop', '../x.desktop', '.desktop', '.hidden.desktop', 'x.txt', '']) {
            assert.equal(autostartPath('/c', id), null, id);
        }
    });
});

describe('dock Open at Login: its state', () => {
    test('no file: off', () => {
        assert.equal(autostartEnabled(null), false);
    });

    test('a plain desktop file: on', () => {
        assert.equal(autostartEnabled(APP), true);
    });

    test('Hidden=true in the main group: off (in another group it does not count)', () => {
        assert.equal(autostartEnabled(APP.replace('Type=Application', 'Type=Application\nHidden=true')), false);
        assert.equal(autostartEnabled(APP.replace('Type=Application', 'Type=Application\nHidden=TRUE')), false);
        assert.equal(autostartEnabled(APP.replace('Type=Application', 'Type=Application\nHidden=false')), true);
    });

    test('X-GNOME-Autostart-enabled=false: off; true: on', () => {
        assert.equal(autostartEnabled(APP.replace('Type=Application', 'Type=Application\nX-GNOME-Autostart-enabled=false')), false);
        assert.equal(autostartEnabled(APP.replace('Type=Application', 'Type=Application\nX-GNOME-Autostart-enabled = False ')), false);
        assert.equal(autostartEnabled(APP.replace('Type=Application', 'Type=Application\nX-GNOME-Autostart-enabled=true')), true);
    });

    test('1 and 0 count as true and false, as GKeyFile reads them', () => {
        const withKey = (k: string) => APP.replace('Type=Application', `Type=Application\n${k}`);
        assert.equal(autostartEnabled(withKey('Hidden=1')), false);
        assert.equal(autostartEnabled(withKey('Hidden=0')), true);
        assert.equal(autostartEnabled(withKey('X-GNOME-Autostart-enabled=0')), false);
        assert.equal(autostartEnabled(withKey('X-GNOME-Autostart-enabled=1')), true);
        // Anything else is not a boolean and switches nothing off.
        assert.equal(autostartEnabled(withKey('Hidden=yes')), true);
        assert.equal(autostartEnabled(withKey('X-GNOME-Autostart-enabled=no')), true);
    });

    test('the last value of a key wins', () => {
        assert.equal(autostartEnabled(APP.replace('Type=Application', 'Hidden=true\nType=Application\nHidden=false')), true);
        assert.equal(autostartEnabled(APP.replace('Type=Application', 'Hidden=false\nType=Application\nHidden=true')), false);
    });

    test('a file without a [Desktop Entry] group (empty, garbage): off', () => {
        assert.equal(autostartEnabled(''), false);
        assert.equal(autostartEnabled('Hidden=false\n'), false);
        assert.equal(autostartEnabled('[Other]\nName=x\n'), false);
    });

    test('CRLF files read the same', () => {
        assert.equal(autostartEnabled(APP.replace(/\n/g, '\r\n')), true);
        assert.equal(autostartEnabled('[Desktop Entry]\r\nHidden=true\r\n'), false);
    });

    test('mainValue ignores comments, localised keys and other groups', () => {
        const t = '# Hidden=true\n[Desktop Entry]\n#Hidden=true\nName[de]=x\nName=y\n[Desktop Action a]\nName=z\n';
        assert.equal(mainValue(t, 'Name'), 'y');
        assert.equal(mainValue(t, 'Hidden'), null);
        assert.equal(mainValue('no group', 'Name'), null);
    });
});

describe('dock Open at Login: the copy we write', () => {
    test('is the app file unchanged when nothing switches it off', () => {
        assert.equal(autostartCopy(APP), APP);
    });

    test('drops Hidden and X-GNOME-Autostart-enabled from the main group only, and is then enabled', () => {
        const src = APP.replace('Type=Application', 'Type=Application\nHidden=true\nX-GNOME-Autostart-enabled=false');
        const copy = autostartCopy(src)!;
        assert.equal(autostartEnabled(src), false);
        assert.equal(autostartEnabled(copy), true);
        assert.ok(!/^X-GNOME-Autostart-enabled/m.test(copy));
        // The action group's own Hidden line stays.
        assert.ok(copy.includes('[Desktop Action new-window]\nName=New Window\nExec=nautilus --new-window\nHidden=true'));
    });

    test('keeps lines that are already on, drops 1/0 lines that are off', () => {
        const src = '[Desktop Entry]\nHidden=false\nX-GNOME-Autostart-enabled=true\nHidden=1\nX-GNOME-Autostart-enabled=0\n';
        assert.equal(autostartCopy(src), '[Desktop Entry]\nHidden=false\nX-GNOME-Autostart-enabled=true\n');
    });

    test('ends with a newline', () => {
        assert.equal(autostartCopy('[Desktop Entry]\nName=x'), '[Desktop Entry]\nName=x\n');
    });

    test('null for text that is not a desktop file', () => {
        assert.equal(autostartCopy(''), null);
        assert.equal(autostartCopy('Name=x'), null);
    });
});

describe('dock Open at Login: switching a file off in place', () => {
    test('adds X-GNOME-Autostart-enabled=false after the main group\'s last line', () => {
        const off = autostartSwitchedOff(APP)!;
        assert.equal(off, APP.replace('Actions=new-window;\n', 'Actions=new-window;\nX-GNOME-Autostart-enabled=false\n'));
        assert.equal(autostartEnabled(off), false);
    });

    test('a main group at the end of the file', () => {
        assert.equal(autostartSwitchedOff('[Desktop Entry]\nExec=x\n'), '[Desktop Entry]\nExec=x\nX-GNOME-Autostart-enabled=false\n');
        assert.equal(autostartSwitchedOff('[Desktop Entry]\nExec=x\n\n\n'), '[Desktop Entry]\nExec=x\nX-GNOME-Autostart-enabled=false\n\n\n');
    });

    test('overrides an earlier X-GNOME-Autostart-enabled=true (the last value wins)', () => {
        const own = '[Desktop Entry]\nX-GNOME-Autostart-enabled=true\nExec=x\n';
        assert.equal(autostartEnabled(autostartSwitchedOff(own)), false);
    });

    test('turning it back on gives the same text', () => {
        for (const own of [APP, '[Desktop Entry]\nX-GNOME-Autostart-enabled=true\nHidden=false\nExec=x --min\n',
            '# comment\n[Desktop Entry]\nExec=y\n\n[Desktop Action a]\nHidden=true\n']) {
            assert.equal(autostartCopy(autostartSwitchedOff(own)!), own, own);
        }
    });

    test('null without a main group', () => {
        assert.equal(autostartSwitchedOff('Name=x\n'), null);
    });
});

describe('dock Open at Login: toggling', () => {
    const never = () => {
        throw new Error('the app file must not be read');
    };
    const OWN = `[Desktop Entry]
Type=Application
Name=Files
Exec=nautilus --minimized
X-GNOME-Autostart-Delay=5

[Desktop Action new-window]
Name=New Window
Exec=nautilus --new-window
Hidden=true
`;

    test('an enabled file that is the dock\'s copy of the app file is removed', () => {
        assert.deepEqual(autostartToggle(autostartCopy(APP), () => APP), {kind: 'remove'});
        // The app file itself carrying an off key: the copy without it is still ours.
        const src = APP.replace('Type=Application', 'Type=Application\nX-GNOME-Autostart-enabled=false');
        assert.deepEqual(autostartToggle(autostartCopy(src), () => src), {kind: 'remove'});
    });

    test('the user\'s own enabled file is switched off in place, not removed', () => {
        const step = autostartToggle(OWN, () => APP);
        assert.equal(step.kind, 'write');
        const text = step.kind === 'write' ? step.text : '';
        assert.equal(text, OWN.replace('X-GNOME-Autostart-Delay=5\n', 'X-GNOME-Autostart-Delay=5\nX-GNOME-Autostart-enabled=false\n'));
        assert.equal(autostartEnabled(text), false);
        assert.equal(mainValue(text, 'Exec'), 'nautilus --minimized');
    });

    test('off then on gives the user\'s file back unchanged', () => {
        const off = autostartToggle(OWN, () => APP);
        assert.equal(off.kind, 'write');
        const on = autostartToggle(off.kind === 'write' ? off.text : null, never);
        assert.deepEqual(on, {kind: 'write', text: OWN});
    });

    test('an enabled file that differs from the copy only slightly is still the user\'s', () => {
        const copy = autostartCopy(APP)!;
        for (const own of [copy.replace('%U', '%F'), `${copy}\n`, copy.replace(/\n/g, '\r\n')]) {
            assert.equal(autostartToggle(own, () => APP).kind, 'write', JSON.stringify(own));
        }
    });

    test('an enabled file with an unreadable app file is switched off in place, never removed', () => {
        for (const source of [() => null, () => 'not a desktop file']) {
            const step = autostartToggle(OWN, source);
            assert.equal(step.kind, 'write');
            assert.equal(autostartEnabled(step.kind === 'write' ? step.text : ''), false);
        }
    });

    test('no file: a copy of the app\'s desktop file is written', () => {
        assert.deepEqual(autostartToggle(null, () => APP), {kind: 'write', text: autostartCopy(APP)});
    });

    test('no file and an unreadable app file: nothing is written', () => {
        assert.equal(autostartToggle(null, () => null).kind, 'fail');
        assert.equal(autostartToggle(null, () => 'not a desktop file').kind, 'fail');
    });

    test('the user\'s own disabled file is re-enabled in place, keeping its Exec', () => {
        const own = OWN.replace('X-GNOME-Autostart-Delay=5\n', 'X-GNOME-Autostart-enabled=false\nX-GNOME-Autostart-Delay=5\n');
        const step = autostartToggle(own, never);
        assert.equal(step.kind, 'write');
        const text = step.kind === 'write' ? step.text : '';
        assert.equal(text, OWN);
        assert.equal(mainValue(text, 'Exec'), 'nautilus --minimized');
        assert.equal(autostartEnabled(text), true);
    });

    test('a file switched off with Hidden=true (or Hidden=1) is re-enabled from its own text', () => {
        const own = '[Desktop Entry]\nType=Application\nExec=foo --quiet\nHidden=true\n';
        assert.deepEqual(autostartToggle(own, never), {kind: 'write', text: '[Desktop Entry]\nType=Application\nExec=foo --quiet\n'});
        assert.deepEqual(autostartToggle(own.replace('true', '1'), never),
            {kind: 'write', text: '[Desktop Entry]\nType=Application\nExec=foo --quiet\n'});
    });

    test('an existing file that is not a desktop file is left alone', () => {
        assert.equal(autostartToggle('garbage\n', never).kind, 'fail');
    });
});
