// The golden fixtures (fixtures/golden/) of this repository never change once on main: the work
// may add one, never edit, delete, rename, change the mode of one or let a checkout rewrite it.
// The rules and their tests are in scripts/ci/golden.mjs.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { goldenRefusals } from '../ci/golden.mjs';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));

test('the work only adds golden fixtures to those of main', () => {
  assert.deepEqual(goldenRefusals(ROOT), [], 'a golden fixture changed: add a new version instead');
});
