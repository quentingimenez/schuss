// The schema is the product here, so its tests are measured like code. Each mutant removes one
// constraint of contracts/bundle.schema.json; some case of fixtures/minimal/cases.json must then
// change verdict. A mutant that no case kills is a constraint that nothing tests.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { BASE, CORPUS, SCHEMA, cases, compile } from './lib/bundle.mjs';

// Mutants that no input can tell from the schema, by path, with the reason.
const EQUIVALENT = new Map([]);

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

// What the schema alone must say of each case: the rules between fields come after it.
const DOCUMENTS = cases(BASE, CORPUS).flatMap(({ text, expected }) => {
  let document;
  try {
    document = JSON.parse(text);
  } catch {
    return [];
  }
  return [{ document, accepted: expected.ok === true || expected.error === 'Inconsistent' }];
});

const ALL = [...mutants(SCHEMA)];

test('every constraint of the bundle schema is needed by a case of the corpus', () => {
  // Without this, a wrong schema would make every mutant look killed.
  const original = compile(SCHEMA);
  for (const { document, accepted } of DOCUMENTS) assert.equal(original(document), accepted);

  const survivors = ALL.filter(({ schema }) => {
    const validate = compile(schema, { strict: false });
    return DOCUMENTS.every(({ document, accepted }) => validate(document) === accepted);
  }).map(({ name }) => name);

  assert.deepEqual(
    survivors.filter((name) => !EQUIVALENT.has(name)),
    [],
  );
  for (const name of EQUIVALENT.keys()) assert.ok(survivors.includes(name), `${name} is no longer equivalent`);
});

test('the mutants cover every kind of constraint the schema uses', () => {
  const kinds = new Set(ALL.map(({ kind }) => kind));
  for (const kind of [...REMOVABLE.map((key) => `no ${key}`), 'required', 'enum', 'type', 'anyOf']) {
    assert.ok(kinds.has(kind), kind);
  }
});
