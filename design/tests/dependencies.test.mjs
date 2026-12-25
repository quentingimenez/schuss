// What the lane installs. It declares every package it imports and every program it runs: the
// root of the repository installs some of the same, and Node and npm would find them there.
// Each override of package.json answers advisories of npm audit. These tests fail as soon as the
// reason for one changes, so that it is checked and removed rather than kept out of habit
// (docs/verification.md, "Les alertes de sécurité des dépendances").
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import STRYKER from '../stryker.config.mjs';

const read = (name) => JSON.parse(readFileSync(new URL(`../${name}`, import.meta.url), 'utf8'));
const LOCK = read('package-lock.json');
const locked = (path) => LOCK.packages[`node_modules/${path}`];
// The version of `name` that `parent` gets: its own copy, or the hoisted one.
const under = (parent, name) => (locked(`${parent}/node_modules/${name}`) ?? locked(name)).version;

const PACKAGE = read('package.json');
const DECLARED = Object.keys({ ...PACKAGE.dependencies, ...PACKAGE.devDependencies });
// The programs that the packages of the lane install, from its lockfile.
const PROGRAMS = DECLARED.flatMap((name) => Object.keys(locked(name).bin ?? {}));

test('package.json declares every package that the JavaScript of the lane imports', () => {
  const sources = ['', 'tests/'].flatMap((dir) =>
    readdirSync(new URL(`../${dir}`, import.meta.url))
      .filter((name) => name.endsWith('.mjs'))
      .map((name) => readFileSync(new URL(`../${dir}${name}`, import.meta.url), 'utf8')),
  );
  const specifiers = sources.flatMap((text) =>
    // A static import or export, a dynamic import, or an import for its effects alone, with the
    // name of the module in single or double quotes. A comment is read too: it can only add.
    [...text.matchAll(/(?:\bfrom\s+|\bimport\s*\(\s*|^import\s+)(['"])(.+?)\1/gm)].map((match) => match[2]),
  );
  const packages = specifiers
    .filter((specifier) => !/^(\.|\/|node:)/.test(specifier))
    .map((specifier) => specifier.split('/').slice(0, specifier.startsWith('@') ? 2 : 1).join('/'));
  assert.deepEqual([...new Set(packages)].sort(), ['@resvg/resvg-wasm', 'fast-png', 'fontkit', 'style-dictionary', 'wawoff2']);
  for (const name of packages) assert.ok(DECLARED.includes(name), `${name} is imported but not in package.json`);
});

test('package.json declares every program that its scripts and Stryker run', () => {
  // Node and npm come with Node; any other program is the bin of a declared package.
  const programs = Object.values(PACKAGE.scripts).flatMap((script) => script.split(/&&|\|\||;|\|/).map((command) => command.trim().split(/\s+/)[0]));
  programs.push(STRYKER.commandRunner.command.split(/\s+/)[0]);
  assert.deepEqual([...new Set(programs)].sort(), ['node', 'stryker']);
  for (const program of programs.filter((name) => !['node', 'npm'].includes(name))) {
    assert.ok(PROGRAMS.includes(program), `${program} is run but no package of package.json installs it`);
  }
  // The command runner and these reporters come with @stryker-mutator/core; another runner, a
  // checker or a plugin is a package of its own.
  assert.ok(DECLARED.includes('@stryker-mutator/core'));
  assert.equal(STRYKER.testRunner, 'command');
  assert.deepEqual(STRYKER.reporters, ['clear-text', 'progress', 'json']);
  assert.deepEqual([STRYKER.checkers, STRYKER.plugins], [undefined, undefined]);
});

test('package.json has these overrides and no other', () => {
  assert.deepEqual(PACKAGE.overrides, {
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
