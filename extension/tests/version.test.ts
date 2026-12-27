/**
 * One product version (MR-13): the extension's package.json, its lock's
 * root entry and metadata.json's `version-name` all carry the Cargo
 * workspace's version, which the installer checks before it installs.
 */

import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const json = (path: string): any => JSON.parse(readFileSync(path, 'utf8'));

/** `version` of the root Cargo.toml's [workspace.package] table. */
function workspaceVersion(): string {
    const toml = readFileSync('../Cargo.toml', 'utf8');
    const table = toml.split(/^\[/m).find(t => t.startsWith('workspace.package]'));
    const match = table?.match(/^version = "([^"]+)"$/m);
    assert.ok(match, 'Cargo.toml has [workspace.package] version');
    return match[1];
}

test('the extension carries the product version everywhere', () => {
    const version = workspaceVersion();
    assert.equal(version, '0.2.0');
    assert.equal(json('package.json').version, version);
    const lock = json('package-lock.json');
    assert.equal(lock.version, version);
    assert.equal(lock.packages[''].version, version);
    assert.equal(json('resources/metadata.json')['version-name'], version);
});
