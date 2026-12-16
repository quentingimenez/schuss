// What the lane installs. Each override of package.json answers advisories of npm audit: these
// tests fail as soon as the reason for one changes, so that it is checked and removed rather than
// kept out of habit (docs/verification.md, "Les alertes de sécurité des dépendances").
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test } from 'vitest';

interface Package {
  dependencies: Record<string, string>;
  devDependencies: Record<string, string>;
  overrides: unknown;
}
interface Locked {
  version: string;
  dependencies?: Record<string, string>;
}

const read = (name: string): unknown =>
  JSON.parse(readFileSync(resolve(import.meta.dirname, '..', name), 'utf8'));
const PACKAGE = read('package.json') as Package;
const LOCK = read('package-lock.json') as { packages: Record<string, Locked | undefined> };
const locked = (path: string) => LOCK.packages[`node_modules/${path}`];
// The version of `name` that `parent` gets: its own copy, or the hoisted one.
const under = (parent: string, name: string) =>
  (locked(`${parent}/node_modules/${name}`) ?? locked(name))?.version;

test('the types of Node are those of the Node that runs the lane, in web.yml', () => {
  const workflow = readFileSync(
    resolve(import.meta.dirname, '../../.github/workflows/web.yml'),
    'utf8',
  );
  const node = /node-version: (\d+)\./.exec(workflow)?.[1];
  expect(node).toBeDefined();
  expect(PACKAGE.devDependencies['@types/node']?.split('.')[0]).toBe(node);
});

test('every dependency has an exact version', () => {
  const declared = Object.entries({ ...PACKAGE.dependencies, ...PACKAGE.devDependencies });
  expect(declared.filter(([, version]) => !/^\d+\.\d+\.\d+$/.test(version))).toEqual([]);
});

test('package.json has these overrides and no other', () => {
  expect(PACKAGE.overrides).toEqual({
    '@stryker-mutator/core': { minimatch: '11.0.13', 'typed-rest-client': { qs: '6.17.2' } },
  });
});

test('Stryker gets minimatch 11.0.13, and its typed-rest-client gets qs 6.17.2', () => {
  // GHSA-g3hv-75wg-m249 and GHSA-c859-jr93-m5j4 affect minimatch up to 11.0.7, so all of the
  // ~10.2.4 that Stryker asks for, as at the root of the repository and in design/.
  expect(locked('@stryker-mutator/core')?.version).toBe('10.1.1');
  expect(locked('@stryker-mutator/core')?.dependencies?.minimatch).toBe('~10.2.4');
  expect(under('@stryker-mutator/core', 'minimatch')).toBe('11.0.13');
  // GHSA-q8mj-m7cp-5q26, GHSA-x5fp-wj9c-mxmx, GHSA-4mjr-xmp4-gh2g and GHSA-6pq8-jhm2-2vcw affect
  // qs up to 6.16.0, and typed-rest-client 2.3.1 pins qs 6.15.1.
  expect(locked('typed-rest-client')?.version).toBe('2.3.1');
  expect(locked('typed-rest-client')?.dependencies?.qs).toBe('6.15.1');
  expect(under('typed-rest-client', 'qs')).toBe('6.17.2');
});
