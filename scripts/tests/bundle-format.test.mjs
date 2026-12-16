// The bundle format (contracts/bundle.schema.json), read by the reference reader of the tests,
// against the expanded corpus that the core reads as well (fixtures/minimal/corpus.jsonl).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  BASE,
  BASE_TEXT,
  CORPUS,
  EXPANDED_PATH,
  SCHEMA,
  cases,
  classify,
  compile,
  readExpanded,
  readText,
  render,
} from './lib/bundle.mjs';

const validate = compile(SCHEMA);
const ALL = readExpanded();

function check(group) {
  const selected = ALL.filter((item) => item.group === group);
  assert.ok(selected.length > 0, `no ${group} case`);
  for (const { name, bytes, expected } of selected) {
    const { reason, ...result } = classify(bytes, validate);
    assert.deepEqual(result, expected, `${name}: ${reason ?? 'read'}`);
  }
}

test('the expanded corpus is up to date with cases.json (npm run fixtures)', () => {
  assert.equal(readText(EXPANDED_PATH), render(cases(BASE, BASE_TEXT, CORPUS)));
});

test('the minimal bundle is valid', () => {
  assert.deepEqual(classify(Buffer.from(BASE_TEXT), validate), { ok: true });
});

test('every valid case of the corpus reads', () => check('valid'));

test('every malformed case of the corpus is refused as malformed', () => check('malformed'));

test('a version the reader does not know is refused before anything else', () => check('unsupported'));

test('every rule between fields refuses its case, which the schema alone accepts', () => {
  check('inconsistent');
  for (const { name, bytes } of ALL.filter((item) => item.group === 'inconsistent')) {
    assert.ok(validate(JSON.parse(bytes)), name);
  }
});

test('the corpus reads resorts all over the world (decision 0005)', () => {
  const { resort, nodes } = BASE;
  // West of Greenwich and south of the equator, with a three-part time zone.
  assert.notEqual(resort.country, 'FR');
  assert.ok(nodes.every((node) => node.lon < 0 && node.lat < 0));
  assert.equal(resort.timezone.split('/').length, 3);
  const valid = (path) => [BASE.resort[path.split('/').at(-1)], ...CORPUS.valid[path]];
  assert.deepEqual(new Set(valid('/resort/difficulty_convention')), new Set(['europe', 'japan', 'north_america']));
  for (const number of ['112', '119', '911']) assert.ok(valid('/resort/emergency_number').includes(number), number);
});
