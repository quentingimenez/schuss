// The schema is the product here, so its tests are measured like code. Each mutant removes one
// constraint of contracts/bundle.schema.json; some case of fixtures/minimal/corpus.jsonl must then
// change verdict. A mutant that no case kills is a constraint that nothing tests. The cases are
// read in full, as the core reads them: the schema also says which numbers are integers.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { SCHEMA, compile, judge, read, readExpanded } from './lib/bundle.mjs';

// Mutants that no input can tell from the schema, by name, with the reason. The reader checks
// these before the schema (contracts/README.md, steps 1 to 3); the schema keeps them for the
// tools that validate a bundle with it alone.
const EQUIVALENT = new Map([
  ['(root): no type', 'step 1 refuses what is not an object'],
  ['(root): required without "format"', 'step 1 refuses a bundle without format'],
  ['(root): required without "format_version"', 'step 2 refuses a bundle without format_version'],
  ['properties/format: no const', 'step 1 refuses another format'],
  ['properties/format_version: no const', 'step 3 reads another version as UnsupportedVersion'],
]);

// Keywords whose removal loosens the schema.
const REMOVABLE = [
  'additionalProperties',
  'const',
  'pattern',
  'format',
  'minimum',
  'maximum',
  'exclusiveMinimum',
  'minLength',
  'maxLength',
  'minItems',
  'maxItems',
  'items',
  'prefixItems',
  '$ref',
  'type',
];
// Keywords that hold a list: each mutant removes one entry.
const LISTS = ['required', 'enum', 'type', 'anyOf', 'oneOf'];
// Keywords whose values are schemas to walk into.
const CHILDREN = ['properties', '$defs'];
const SUBSCHEMAS = ['items'];
const SUBSCHEMA_LISTS = ['prefixItems', 'anyOf', 'oneOf'];

function* mutants(schema) {
  function* walk(node, path) {
    const mutate = function* (kind, name, change) {
      const copy = structuredClone(schema);
      change(path.reduce((child, key) => child[key], copy));
      yield { kind, name: `${path.join('/') || '(root)'}: ${name}`, schema: copy };
    };
    for (const key of REMOVABLE) {
      if (key in node) {
        yield* mutate(`no ${key}`, `no ${key}`, (copy) => {
          delete copy[key];
        });
      }
    }
    for (const key of LISTS) {
      // An enum or a type of one entry has nothing to remove; a single required key does.
      if (Array.isArray(node[key]) && node[key].length > (key === 'required' ? 0 : 1)) {
        for (const [i, entry] of node[key].entries()) {
          yield* mutate(key, `${key} without ${JSON.stringify(entry)}`, (copy) => {
            copy[key].splice(i, 1);
          });
        }
      }
    }
    for (const key of CHILDREN) {
      for (const name of Object.keys(node[key] ?? {})) yield* walk(node[key][name], [...path, key, name]);
    }
    for (const key of SUBSCHEMAS) {
      if (node[key] && typeof node[key] === 'object') yield* walk(node[key], [...path, key]);
    }
    for (const key of SUBSCHEMA_LISTS) {
      for (const i of (node[key] ?? []).keys()) yield* walk(node[key][i], [...path, key, i]);
    }
  }
  yield* walk(schema, []);
}

// Each case of the expanded corpus, read once: the schema only changes what follows the reading.
const CASES = readExpanded().map(({ name, bytes, expected }) => ({ name, read: read(bytes), expected }));
// The verdict of the reader, without its reason. A mutant can let through what the rules between
// fields cannot read: the reader then crashes, which is a verdict of its own.
function verdict(input, validate) {
  try {
    const { reason, ...rest } = judge(input, validate);
    return JSON.stringify(rest);
  } catch (error) {
    return `crash: ${error.message}`;
  }
}

const ALL = [...mutants(SCHEMA)];

test('every constraint of the bundle schema is needed by a case of the corpus', () => {
  // Without this, a wrong schema would make every mutant look killed.
  const original = compile(SCHEMA);
  for (const { name, read: input, expected } of CASES) {
    assert.equal(verdict(input, original), JSON.stringify(expected), name);
  }

  const survivors = ALL.filter(({ schema }) => {
    const validate = compile(schema, { strict: false });
    return CASES.every(({ read: input, expected }) => verdict(input, validate) === JSON.stringify(expected));
  }).map(({ name }) => name);

  assert.deepEqual(
    survivors.filter((name) => !EQUIVALENT.has(name)),
    [],
  );
  for (const name of EQUIVALENT.keys()) assert.ok(survivors.includes(name), `${name} is no longer equivalent`);
});

// Keys that say nothing about what the schema accepts.
const ANNOTATIONS = ['$schema', '$id', 'title', 'description'];

test('the mutants reach every keyword of the schema', () => {
  const known = new Set([...REMOVABLE, ...LISTS, ...CHILDREN, ...SUBSCHEMAS, ...SUBSCHEMA_LISTS, ...ANNOTATIONS]);
  const walk = (node, path) => {
    for (const key of Object.keys(node)) assert.ok(known.has(key), `${path || '(root)'}: ${key} is never mutated`);
    for (const key of CHILDREN) {
      for (const [name, child] of Object.entries(node[key] ?? {})) walk(child, `${path}/${key}/${name}`);
    }
    for (const key of SUBSCHEMAS) if (node[key] && typeof node[key] === 'object') walk(node[key], `${path}/${key}`);
    for (const key of SUBSCHEMA_LISTS) for (const [i, child] of (node[key] ?? []).entries()) walk(child, `${path}/${key}/${i}`);
  };
  walk(SCHEMA, '');
  const kinds = new Set(ALL.map(({ kind }) => kind));
  for (const kind of ['required', 'enum', 'type', 'anyOf', 'no pattern', 'no maximum', 'no $ref']) assert.ok(kinds.has(kind), kind);
});
