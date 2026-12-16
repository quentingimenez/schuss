// What the lane installs, at exact versions. Each override of package.json answers advisories of
// npm audit: these tests fail as soon as the reason for one changes, so that it is checked and
// removed rather than kept out of habit (docs/verification.md).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (name) => JSON.parse(readFileSync(new URL(`../${name}`, import.meta.url), 'utf8'));
const PACKAGE = read('package.json');
const LOCK = read('package-lock.json');
const locked = (path) => LOCK.packages[`node_modules/${path}`];
// The version of `name` that `parent` gets: its own copy, or the hoisted one.
const under = (parent, name) => (locked(`${parent}/node_modules/${name}`) ?? locked(name)).version;

test('package.json pins the validator of MapLibre and Stryker, with these overrides and no other', () => {
  assert.deepEqual(PACKAGE.devDependencies, { '@maplibre/maplibre-gl-style-spec': '27.4.0', '@stryker-mutator/core': '10.1.1' });
  assert.equal(PACKAGE.dependencies, undefined);
  assert.equal(locked('@maplibre/maplibre-gl-style-spec').version, '27.4.0');
  assert.deepEqual(PACKAGE.overrides, { '@stryker-mutator/core': { minimatch: '11.0.13', 'typed-rest-client': { qs: '6.17.2' } } });
});

test('Stryker gets minimatch 11.0.13, and its typed-rest-client gets qs 6.17.2', () => {
  // GHSA-g3hv-75wg-m249 and GHSA-c859-jr93-m5j4 affect minimatch up to 11.0.7, so all of the
  // ~10.2.4 that Stryker asks for, as in design/ and at the root of the repository.
  assert.equal(locked('@stryker-mutator/core').version, '10.1.1');
  assert.equal(locked('@stryker-mutator/core').dependencies.minimatch, '~10.2.4');
  assert.equal(under('@stryker-mutator/core', 'minimatch'), '11.0.13');
  // GHSA-q8mj-m7cp-5q26, GHSA-x5fp-wj9c-mxmx, GHSA-4mjr-xmp4-gh2g and GHSA-6pq8-jhm2-2vcw affect qs
  // up to 6.16.0, and typed-rest-client 2.3.1 pins qs 6.15.1.
  assert.equal(locked('typed-rest-client').version, '2.3.1');
  assert.equal(locked('typed-rest-client').dependencies.qs, '6.15.1');
  assert.equal(under('typed-rest-client', 'qs'), '6.17.2');
});
