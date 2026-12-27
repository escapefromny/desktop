// The Mission Control and Launchpad keys (DK-65): where the overview is,
// read from its facts, and what each key does there, for every state:
// hidden, opening and open on either page, closing from either page, and
// no overview at all. Also the schema keys they are bound from.

import {describe, test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

import {
    KEYS_ENABLED_KEY, keyStep, LAUNCH_KEYS, LAUNCHPAD_KEY, launchpadStep, MISSION_CONTROL_KEY, missionControlStep,
    overviewPageOf, type OverviewFacts,
} from '../src/launch-keys/model.js';

const SCHEMA = readFileSync('schemas/org.gnome.shell.extensions.escapefromny.gschema.xml', 'utf8');

const facts = (visibleTarget: boolean, animationInProgress: boolean, appsChecked: boolean): OverviewFacts =>
    ({isDummy: false, visibleTarget, animationInProgress, appsChecked});

/** Every state the overview can be in, by name. */
const STATES = {
    'hidden': facts(false, false, false),
    'hidden, Show Apps button left checked': facts(false, false, true),
    'opening on the window picker': facts(true, true, false),
    'opening on the app grid': facts(true, true, true),
    'open on the window picker': facts(true, false, false),
    'open on the app grid': facts(true, false, true),
    'closing from the window picker': facts(false, true, false),
    'closing from the app grid': facts(false, true, true),
} as const;

type State = keyof typeof STATES;

describe('launch keys: where the overview is', () => {
    const PAGE: Record<State, string> = {
        'hidden': 'closed',
        'hidden, Show Apps button left checked': 'closed',
        'opening on the window picker': 'windows',
        'opening on the app grid': 'apps',
        'open on the window picker': 'windows',
        'open on the app grid': 'apps',
        'closing from the window picker': 'closing',
        'closing from the app grid': 'closing',
    };
    for (const [name, f] of Object.entries(STATES) as [State, OverviewFacts][]) {
        test(`${name}: ${PAGE[name]}`, () => assert.equal(overviewPageOf(f), PAGE[name]));
    }

    test('the eight fact combinations are all covered', () => {
        const seen = new Set(Object.values(STATES).map(f => `${f.visibleTarget}${f.animationInProgress}${f.appsChecked}`));
        assert.equal(seen.size, 8);
    });
});

describe('launch keys: Launchpad', () => {
    const STEP: Record<State, object> = {
        'hidden': {kind: 'show-apps'},
        'hidden, Show Apps button left checked': {kind: 'show-apps'},
        // showApps() is a no-op while the overview is shown: switch the page instead.
        'opening on the window picker': {kind: 'apps-button', checked: true},
        'opening on the app grid': {kind: 'hide'},
        'open on the window picker': {kind: 'apps-button', checked: true},
        'open on the app grid': {kind: 'hide'},
        // showApps() during a close only reopens the window picker: wait for the close to end.
        'closing from the window picker': {kind: 'show-apps-after-close'},
        'closing from the app grid': {kind: 'show-apps-after-close'},
    };
    for (const [name, f] of Object.entries(STATES) as [State, OverviewFacts][]) {
        test(`${name}: ${JSON.stringify(STEP[name])}`, () => {
            assert.deepEqual(launchpadStep(f), STEP[name]);
            assert.deepEqual(keyStep('launchpad', f), STEP[name]);
        });
    }

    test('shows the app grid whenever it is not showing, hides the overview only when it is', () => {
        for (const f of Object.values(STATES)) {
            const grid = f.visibleTarget && f.appsChecked;
            assert.equal(launchpadStep(f).kind === 'hide', grid, JSON.stringify(f));
        }
    });

    test('never showApps() while the overview is open or opening (a no-op there)', () => {
        for (const f of Object.values(STATES).filter(s => s.visibleTarget)) {
            assert.notEqual(launchpadStep(f).kind, 'show-apps', JSON.stringify(f));
        }
    });

    test('pressed twice from hidden: the app grid, then closed', () => {
        assert.deepEqual(launchpadStep(STATES.hidden), {kind: 'show-apps'});
        // showApps() opens on the app grid, the button checked as the opening starts.
        assert.deepEqual(launchpadStep(STATES['opening on the app grid']), {kind: 'hide'});
        assert.deepEqual(launchpadStep(STATES['open on the app grid']), {kind: 'hide'});
    });

    test('no overview at all: nothing', () => {
        for (const f of Object.values(STATES)) {
            assert.deepEqual(launchpadStep({...f, isDummy: true}), {kind: 'none'});
        }
    });
});

describe('launch keys: Mission Control', () => {
    test('the overview\'s own toggle in every state', () => {
        for (const [name, f] of Object.entries(STATES)) {
            assert.deepEqual(missionControlStep(f), {kind: 'toggle'}, name);
            assert.deepEqual(keyStep('mission-control', f), {kind: 'toggle'}, name);
        }
    });

    test('no overview at all: nothing', () => {
        for (const f of Object.values(STATES)) {
            assert.deepEqual(missionControlStep({...f, isDummy: true}), {kind: 'none'});
            assert.deepEqual(keyStep('mission-control', {...f, isDummy: true}), {kind: 'none'});
        }
    });
});

describe('launch keys: settings', () => {
    test('the two bindings, Mission Control first, by their schema keys', () => {
        assert.deepEqual(LAUNCH_KEYS.map(k => [k.key, k.action]),
            [[MISSION_CONTROL_KEY, 'mission-control'], [LAUNCHPAD_KEY, 'launchpad']]);
        assert.equal(MISSION_CONTROL_KEY, 'key-mission-control');
        assert.equal(LAUNCHPAD_KEY, 'key-launchpad');
        assert.equal(KEYS_ENABLED_KEY, 'keys-enabled');
    });

    test('schema: keys-enabled defaults on', () => {
        assert.match(SCHEMA, /<key name="keys-enabled" type="b">\s*<default>true<\/default>/);
    });

    test('schema: Mission Control is XF86LaunchA and Launchpad XF86LaunchB by default', () => {
        assert.match(SCHEMA, /<key name="key-mission-control" type="as">\s*<default>\['XF86LaunchA'\]<\/default>/);
        assert.match(SCHEMA, /<key name="key-launchpad" type="as">\s*<default>\['XF86LaunchB'\]<\/default>/);
    });

    test('preferences titles say a blank entry unbinds', () => {
        for (const k of LAUNCH_KEYS) assert.match(k.title, /blank for none/);
    });
});
