// Each override of package.json answers an advisory. These tests fail as soon as the reason for
// one changes, so that it is checked and removed rather than kept out of habit.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => JSON.parse(readFileSync(new URL(`../../${path}`, import.meta.url)));
const LOCK = read('package-lock.json');
const resolved = (path) => LOCK.packages[`node_modules/${path}`];

test('Stryker gets minimatch 11.0.13, past the advisories of its own range', () => {
  // Under Stryker only: another package keeps the minimatch it asks for.
  assert.deepEqual(read('package.json').overrides, { '@stryker-mutator/core': { minimatch: '11.0.13' } });
  assert.equal(resolved('@stryker-mutator/core').version, '10.1.1');
  // GHSA-g3hv-75wg-m249 and GHSA-c859-jr93-m5j4 affect minimatch up to 11.0.7, so all of the
  // ~10.2.4 that Stryker asks for. Once it asks for something else, check the advisories again:
  // the override goes when its range is safe (docs/verification.md).
  assert.equal(resolved('@stryker-mutator/core').dependencies.minimatch, '~10.2.4');
  const minimatch = resolved('@stryker-mutator/core/node_modules/minimatch') ?? resolved('minimatch');
  assert.equal(minimatch.version, '11.0.13');
});
