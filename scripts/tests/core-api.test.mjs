// The API of the core (contracts/schuss.udl) and the texts of the apps (strings/fr.json), against
// each other and against the bundle format they report on.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { SCHEMA, readExpanded } from './lib/bundle.mjs';
import { parseStrict } from './lib/json.mjs';

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
const UDL = read('contracts/schuss.udl').replace(/\/\/.*$/gm, '');
const TEXTS_FILE = read('strings/fr.json');
const TEXTS = JSON.parse(TEXTS_FILE);

// The members of each `[Error] interface` of the UDL: { name, fields: [{ type, name }] }.
function errors() {
  const found = new Map();
  for (const [, name, body] of UDL.matchAll(/\[Error\]\s*interface (\w+) \{([^}]*)\};/g)) {
    const variants = body
      .split(';')
      .map((member) => member.trim())
      .filter(Boolean)
      .map((member) => {
        const [, variant, list] = /^(\w+)\((.*)\)$/s.exec(member);
        const fields = list
          .split(',')
          .map((field) => field.trim())
          .filter(Boolean)
          .map((field) => {
            const [type, name] = field.split(/\s+/);
            return { type, name };
          });
        return { name: variant, fields };
      });
    found.set(name, variants);
  }
  return found;
}

// The field names of a dictionary of the UDL.
function fields(dictionary) {
  const [, body] = new RegExp(`dictionary ${dictionary} \\{([^}]*)\\};`).exec(UDL);
  return body
    .split(';')
    .map((member) => member.trim())
    .filter(Boolean)
    .map((member) => member.split(/\s+/).at(-1));
}

// The values of an enum of the UDL.
function values(enumeration) {
  const [, body] = new RegExp(`enum ${enumeration} \\{([^}]*)\\};`).exec(UDL);
  return [...body.matchAll(/"(\w+)"/g)].map(([, value]) => value);
}

const snake = (name) => name.replace(/[A-Z]/g, (letter, at) => (at === 0 ? '' : '_') + letter.toLowerCase());
const pascal = (name) => name.replace(/(^|_)([a-z])/g, (_, __, letter) => letter.toUpperCase());

test('no field of an error of the core is named like a field of Kotlin exceptions', () => {
  const all = errors();
  assert.ok(all.size > 0, 'no [Error] interface');
  for (const [name, variants] of all) {
    for (const variant of variants) {
      for (const field of variant.fields) {
        assert.ok(!['message', 'cause'].includes(field.name), `${name}.${variant.name}.${field.name}`);
      }
    }
  }
});

test('the core refuses a bundle with the errors of the reference reader', () => {
  const variants = errors().get('BundleError').map(({ name }) => name);
  const reader = new Set(readExpanded().flatMap(({ expected }) => expected.error ?? []));
  assert.deepEqual(variants.toSorted(), [...reader].sort());
  const unsupported = errors().get('BundleError').find(({ name }) => name === 'UnsupportedVersion');
  // The version found, as the reader gives it: an integer from 0 to 4294967295.
  assert.deepEqual(unsupported.fields, [{ type: 'u32', name: 'found' }]);
});

test('each error of a bundle has its text, and no other error has one', () => {
  const expected = errors()
    .get('BundleError')
    .map(({ name }) => `bundle.error.${snake(name)}`);
  const texts = Object.keys(TEXTS).filter((key) => key.startsWith('bundle.error.'));
  assert.deepEqual(texts.toSorted(), expected.toSorted());
});

test('the summary gives the apps every field of the resort in the bundle', () => {
  const summary = fields('ResortSummary');
  for (const field of [...Object.keys(SCHEMA.$defs.resort.properties), 'attribution', 'runs', 'lifts', 'pois']) {
    assert.ok(summary.includes(field), field);
  }
  assert.deepEqual(fields('BoundingBox'), ['west', 'south', 'east', 'north']);
  assert.deepEqual(
    values('DifficultyConvention'),
    SCHEMA.$defs.resort.properties.difficulty_convention.enum.map(pascal),
  );
});

test('every text has a dotted lowercase key and a trimmed, non-empty value', () => {
  assert.ok(Object.keys(TEXTS).length > 0);
  for (const [key, value] of Object.entries(TEXTS)) {
    assert.match(key, /^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$/, key);
    assert.equal(typeof value, 'string', key);
    assert.notEqual(value.trim(), '', key);
    assert.equal(value, value.trim(), key);
  }
});

test('the texts have each key once', () => {
  assert.doesNotThrow(() => parseStrict(TEXTS_FILE));
});

test('the texts say tu, never vous', () => {
  // French words that end in -ez without being a vous imperative.
  const allowed = new Set(['chez', 'assez', 'nez', 'rez']);
  for (const [key, value] of Object.entries(TEXTS)) {
    assert.doesNotMatch(value, /(?<!\p{L})(vous|votre|vos)(?!\p{L})/iu, key);
    for (const [word] of value.matchAll(/(?<!\p{L})\p{L}*ez(?!\p{L})/giu)) {
      assert.ok(allowed.has(word.toLowerCase()), `${key}: ${word}`);
    }
  }
});

test('the variables of the texts are lowercase names in braces', () => {
  for (const [key, value] of Object.entries(TEXTS)) {
    const rest = value.replace(/\{[a-z][a-z0-9_]*\}/g, '');
    assert.doesNotMatch(rest, /[{}]/, key);
  }
});
