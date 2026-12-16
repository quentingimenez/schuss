// Each override of package.json answers advisories of npm audit. These tests fail as soon as the
// reason for one changes, so that it is checked and removed rather than kept out of habit
// (docs/verification.md, "Les alertes de sécurité des dépendances").
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (name) => JSON.parse(readFileSync(new URL(`../${name}`, import.meta.url), 'utf8'));
const LOCK = read('package-lock.json');
const locked = (path) => LOCK.packages[`node_modules/${path}`];
// The version of `name` that `parent` gets: its own copy, or the hoisted one.
const under = (parent, name) => (locked(`${parent}/node_modules/${name}`) ?? locked(name)).version;

test('package.json has these overrides and no other', () => {
  assert.deepEqual(read('package.json').overrides, {
    '@stryker-mutator/core': { minimatch: '11.0.13', 'typed-rest-client': { qs: '6.17.2' } },
    '@bundled-es-modules/glob': { glob: '14.0.9' },
  });
});

test('Stryker gets minimatch 11.0.13, and its typed-rest-client gets qs 6.17.2', () => {
  // GHSA-g3hv-75wg-m249 and GHSA-c859-jr93-m5j4 affect minimatch up to 11.0.7, so all of the
  // ~10.2.4 that Stryker asks for, as at the root of the repository.
  assert.equal(locked('@stryker-mutator/core').version, '10.1.1');
  assert.equal(locked('@stryker-mutator/core').dependencies.minimatch, '~10.2.4');
  assert.equal(under('@stryker-mutator/core', 'minimatch'), '11.0.13');
  // GHSA-q8mj-m7cp-5q26, GHSA-x5fp-wj9c-mxmx, GHSA-4mjr-xmp4-gh2g and GHSA-6pq8-jhm2-2vcw affect qs
  // up to 6.16.0, and typed-rest-client 2.3.1 pins qs 6.15.1.
  assert.equal(locked('typed-rest-client').version, '2.3.1');
  assert.equal(locked('typed-rest-client').dependencies.qs, '6.15.1');
  assert.equal(under('typed-rest-client', 'qs'), '6.17.2');
});

test('Style Dictionary gets glob 14.0.9 through @bundled-es-modules/glob', () => {
  // GHSA-qxr8-q827-836c and GHSA-c6wh-w8c3-cv3g affect glob up to 14.0.5, so all of the ^13.0.6
  // that @bundled-es-modules/glob asks for; its entry for Node re-exports glob/raw, which 14.0.9
  // exports too. glob 14 also brings a minimatch past the advisories above.
  assert.equal(locked('style-dictionary').dependencies['@bundled-es-modules/glob'], '^13.0.6-hotfix.0');
  assert.equal(locked('@bundled-es-modules/glob').version, '13.0.6');
  assert.equal(locked('@bundled-es-modules/glob').dependencies.glob, '^13.0.6');
  assert.equal(under('@bundled-es-modules/glob', 'glob'), '14.0.9');
  assert.equal(under('glob', 'minimatch'), '11.0.13');
});
