// The API of the core (contracts/schuss.udl) and the texts of the apps (strings/fr.json), against
// each other, against their README and spec, and against the bundle format they report on.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { SCHEMA, readExpanded } from './lib/bundle.mjs';
import { parseStrict } from './lib/json.mjs';

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
const UDL_FILE = read('contracts/schuss.udl');
const UDL = UDL_FILE.replace(/\/\/.*$/gm, '');
const README = read('contracts/README.md');
const CONNECTIVITY_SPEC = read('docs/specs/connexite.md');
const TEXTS_FILE = read('strings/fr.json');
const TEXTS = JSON.parse(TEXTS_FILE);

// The sha256 of the UDL without its comments, its spaces collapsed, for each version of the API.
// Add a line with each new version; never edit a line once merged.
const FINGERPRINTS = new Map([[1, 'ccba8337f127b02c110a0018baa1d0b0209e16f6fd0bdeb603d0e651bffb6c9d']]);

// Members of Kotlin's Throwable that a field of an error would clash with, once UniFFI names it
// in lowerCamelCase (uniffi-rs #2938).
const THROWABLE = ['message', 'cause', 'localizedMessage', 'stackTrace', 'suppressed'];

// The members of a `name(type name, …)` list: [{ type, name }].
const parameters = (list) =>
  list
    .split(',')
    .map((field) => field.trim())
    .filter(Boolean)
    .map((field) => {
      const [type, name] = field.split(/\s+/);
      return { type, name };
    });

// The members of each interface of the UDL whose attributes include Error:
// name → [{ name, fields: [{ type, name }] }].
function errors() {
  const found = new Map();
  for (const [, attributes, name, body] of UDL.matchAll(/\[([^\]]*)\]\s*interface (\w+) \{([^}]*)\};/g)) {
    if (!attributes.split(',').map((attribute) => attribute.trim()).includes('Error')) continue;
    const variants = body
      .split(';')
      .map((member) => member.trim())
      .filter(Boolean)
      .map((member) => {
        const [, variant, list] = /^(\w+)\((.*)\)$/s.exec(member);
        return { name: variant, fields: parameters(list) };
      });
    found.set(name, variants);
  }
  return found;
}

// The functions of the namespace: name → { attributes, returns, args }.
function functions() {
  const [, body] = /namespace \w+ \{([^}]*)\};/.exec(UDL);
  const found = new Map();
  for (const [, attributes, returns, name, list] of body.matchAll(/(?:\[([^\]]*)\]\s*)?([\w<>?]+) (\w+)\(([^)]*)\);/g)) {
    found.set(name, {
      attributes: attributes?.split(',').map((attribute) => attribute.trim()) ?? [],
      returns,
      args: parameters(list),
    });
  }
  return found;
}

// The fields of a dictionary of the UDL: [{ type, name }].
function fields(dictionary) {
  const [, body] = new RegExp(`dictionary ${dictionary} \\{([^}]*)\\};`).exec(UDL);
  return body
    .split(';')
    .map((member) => member.trim())
    .filter(Boolean)
    .map((member) => {
      const [, type, name] = /^(.+)\s(\w+)$/s.exec(member);
      return { type: type.trim(), name };
    });
}

// The values of an enum of the UDL.
function values(enumeration) {
  const [, body] = new RegExp(`enum ${enumeration} \\{([^}]*)\\};`).exec(UDL);
  return [...body.matchAll(/"(\w+)"/g)].map(([, value]) => value);
}

// The rows of the first table under a Markdown heading, as arrays of cells without backticks.
function table(markdown, heading) {
  const start = markdown.indexOf(`\n${heading}\n`);
  assert.notEqual(start, -1, heading);
  const lines = markdown.slice(start + 1).split('\n').slice(1);
  const first = lines.findIndex((line) => line.startsWith('|'));
  assert.notEqual(first, -1, `no table under ${heading}`);
  const end = lines.findIndex((line, at) => at > first && !line.startsWith('|'));
  return lines
    .slice(first + 2, end === -1 ? undefined : end)
    .map((line) => line.split('|').slice(1, -1).map((cell) => cell.trim().replace(/^`(.*)`$/, '$1')));
}

const snake = (name) => name.replace(/[A-Z]/g, (letter, at) => (at === 0 ? '' : '_') + letter.toLowerCase());
const pascal = (name) => name.replace(/(^|_)([a-z])/g, (_, __, letter) => letter.toUpperCase());
// UniFFI's Kotlin names (heck's lowerCamelCase): words split at underscores and lower-to-upper.
const lowerCamel = (name) =>
  name
    .split(/_+|(?<=[a-z0-9])(?=[A-Z])/)
    .filter(Boolean)
    .map((word, at) => (at === 0 ? word.toLowerCase() : word[0].toUpperCase() + word.slice(1).toLowerCase()))
    .join('');
// The smallest unsigned UDL integer that holds every value up to the largest.
const unsigned = (largest) => ['u8', 'u16', 'u32', 'u64'].find((type) => largest < 2 ** Number(type.slice(1)));

// The schema node a $ref names, or the node itself.
const resolve = (node) => (node.$ref ? resolve(SCHEMA.$defs[node.$ref.replace('#/$defs/', '')]) : node);

// The dictionaries of the UDL that carry an array of the schema, by property name.
const RECORDS = { bbox: 'BoundingBox' };

// The UDL type that carries a property of the schema, with `?` exactly when the schema admits null.
function udlType(property, node) {
  const options = (resolve(node).anyOf ?? [node]).map(resolve);
  const nullable = options.some(({ type, enum: listed }) => [type].flat().includes('null') || listed?.includes(null));
  const kinds = new Set(options.flatMap(({ type }) => [type].flat()).filter((type) => type && type !== 'null'));
  let base;
  if (options.some(({ enum: listed }) => listed)) base = pascal(property);
  else if (kinds.size !== 1) assert.fail(`${property}: ${[...kinds]}`);
  else if (kinds.has('string')) base = 'string';
  else if (kinds.has('number')) base = 'f64';
  else if (kinds.has('integer')) base = unsigned(Math.max(...options.map(({ maximum }) => maximum)));
  else if (kinds.has('array')) base = RECORDS[property];
  assert.ok(base, `${property}: no UDL type for ${[...kinds]}`);
  return nullable ? `${base}?` : base;
}

test('no field of an error of the core is named like a member of Kotlin exceptions', () => {
  const all = errors();
  assert.ok(all.has('BundleError'), 'no [Error] interface BundleError');
  for (const [name, variants] of all) {
    for (const variant of variants) {
      for (const field of variant.fields) {
        assert.ok(!THROWABLE.includes(lowerCamel(field.name)), `${name}.${variant.name}.${field.name}`);
      }
    }
  }
});

test('the core refuses a bundle with the errors of the reference reader', () => {
  const variants = errors().get('BundleError').map(({ name }) => name);
  const reader = new Set(readExpanded().flatMap(({ expected }) => expected.error ?? []));
  assert.deepEqual(variants.toSorted(), [...reader].sort());
});

test('each error of a bundle carries its reason, or the version found', () => {
  const variants = new Map(errors().get('BundleError').map(({ name, fields: list }) => [name, list]));
  for (const name of ['Malformed', 'Inconsistent']) {
    assert.deepEqual(variants.get(name), [{ type: 'string', name: 'reason' }], name);
  }
  // Every version the reference reader reports fits the type, the largest one included.
  const found = readExpanded().flatMap(({ expected }) => expected.found ?? []);
  assert.ok(found.length > 0);
  assert.deepEqual(variants.get('UnsupportedVersion'), [{ type: unsigned(Math.max(...found)), name: 'found' }]);
});

test('the core reads a bundle from its bytes and throws a bundle error', () => {
  // Step 1 of the reading order decodes the bytes: a string argument would skip it.
  assert.deepEqual(functions().get('open_bundle'), {
    attributes: ['Throws=BundleError'],
    returns: 'Resort',
    args: [{ type: 'bytes', name: 'data' }],
  });
});

test('each error of a bundle has its text, and no other error has one', () => {
  const expected = errors()
    .get('BundleError')
    .map(({ name }) => `bundle.error.${snake(name)}`);
  const texts = Object.keys(TEXTS).filter((key) => key.startsWith('bundle.error.'));
  assert.deepEqual(texts.toSorted(), expected.toSorted());
});

test('the summary gives the apps every field of the resort in the bundle, with its type', () => {
  const summary = new Map(fields('ResortSummary').map(({ type, name }) => [name, type]));
  const resort = { ...SCHEMA.$defs.resort.properties, attribution: SCHEMA.properties.attribution };
  for (const [property, node] of Object.entries(resort)) {
    assert.equal(summary.get(property), udlType(property, node), property);
  }
  for (const count of ['runs', 'lifts', 'pois']) assert.equal(summary.get(count), 'u32', count);
  assert.equal(summary.size, Object.keys(resort).length + 3);
  assert.deepEqual(
    fields('BoundingBox'),
    ['west', 'south', 'east', 'north'].map((name) => ({ type: 'f64', name })),
  );
  assert.deepEqual(
    values('DifficultyConvention'),
    SCHEMA.$defs.resort.properties.difficulty_convention.enum.map(pascal),
  );
});

test('the connectivity gives the fields of its spec, in its order', () => {
  const spec = table(CONNECTIVITY_SPEC, '## Le résultat').map(([name, type]) => ({ type, name }));
  assert.ok(spec.length > 0);
  assert.deepEqual(fields('Connectivity'), spec);
});

test('the API changes only with its version', () => {
  const [, version] = /\| \[`schuss\.udl`\]\(schuss\.udl\) \| API (\d+) \|/.exec(README);
  assert.match(UDL_FILE, new RegExp(`^// .*: version ${version}$`, 'm'));
  assert.equal(Number(version), Math.max(...FINGERPRINTS.keys()));
  const fingerprint = createHash('sha256').update(UDL.replace(/\s+/g, ' ').trim()).digest('hex');
  assert.equal(
    fingerprint,
    FINGERPRINTS.get(Number(version)),
    'the API changed: give it a new version, its note, and its line here',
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

test('each kind of place has its text, and no other kind does', () => {
  const kinds = SCHEMA.$defs.poi.properties.kind.enum.map((kind) => `poi.kind.${kind}`);
  const texts = Object.keys(TEXTS).filter((key) => key.startsWith('poi.kind.'));
  assert.deepEqual(texts.toSorted(), kinds.toSorted());
});

test('the texts say tu, never vous', () => {
  // French words that end in -ez without being a vous imperative.
  const allowed = new Set(['chez', 'assez', 'nez', 'rez']);
  for (const [key, text] of Object.entries(TEXTS)) {
    // A meeting point is a rendez-vous, whoever speaks.
    const value = text.replace(/(?<!\p{L})rendez-vous(?!\p{L})/giu, '');
    assert.doesNotMatch(value, /(?<!\p{L})(vous|votre|vos|vôtres?)(?!\p{L})/iu, key);
    // The vous imperatives that do not end in -ez.
    assert.doesNotMatch(value, /(?<!\p{L})(faites|dites)-|(?:^|[.!?…]\s+)(faites|dites)(?!\p{L})/iu, key);
    for (const [word] of value.matchAll(/(?<!\p{L})\p{L}*ez(?!\p{L})/giu)) {
      assert.ok(allowed.has(word.toLowerCase()), `${key}: ${word}`);
    }
  }
});

test('no sentence of the texts starts with an infinitive', () => {
  // French words that end in -er or -ir without being an infinitive.
  const allowed = new Set(['hier', 'hiver', 'super', 'premier', 'dernier', 'plaisir', 'avenir']);
  for (const [key, value] of Object.entries(TEXTS)) {
    for (const [, word] of value.matchAll(/(?:^|[.!?…]\s+)(\p{L}+(?:er|ir))(?!\p{L})/giu)) {
      assert.ok(allowed.has(word.toLowerCase()), `${key}: ${word}`);
    }
  }
});

test('the texts keep a non-breaking space before : ; ! ? » and after «', () => {
  for (const [key, value] of Object.entries(TEXTS)) {
    assert.doesNotMatch(value, /[ \t\n][:;!?»]|«[ \t\n]/u, key);
  }
});

test('the variables of the texts are lowercase names in braces, each described in the README', () => {
  const described = new Map(table(README, '### Les variables').map(([name, meaning]) => [name, meaning]));
  const summary = new Set(fields('ResortSummary').map(({ name }) => name));
  for (const [name, meaning] of described) {
    assert.match(name, /^\{[a-z][a-z0-9_]*\}$/, name);
    const [, field] = /`ResortSummary\.(\w+)`/.exec(meaning) ?? [];
    assert.ok(summary.has(field), `${name}: ${meaning}`);
  }
  const used = new Set();
  for (const [key, value] of Object.entries(TEXTS)) {
    for (const [variable] of value.matchAll(/\{[a-z][a-z0-9_]*\}/g)) {
      assert.ok(described.has(variable), `${key}: ${variable}`);
      used.add(variable);
    }
    assert.doesNotMatch(value.replace(/\{[a-z][a-z0-9_]*\}/g, ''), /[{}]/, key);
  }
  assert.deepEqual([...used].sort(), [...described.keys()].sort());
});
