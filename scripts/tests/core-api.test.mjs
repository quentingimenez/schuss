// The API of the core (contracts/schuss.udl) and the texts of the apps (strings/fr.json), against
// each other, against their README and spec, and against the bundle format they report on.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import { SCHEMA, U32_MAX, readExpanded } from './lib/bundle.mjs';
import { parseStrict } from './lib/json.mjs';

const at = (path) => new URL(`../../${path}`, import.meta.url);
const read = (path) => readFileSync(at(path), 'utf8');
const UDL_FILE = read('contracts/schuss.udl');
// The UDL without its comments, in one pass: the leftmost comment wins, so a `/*` inside a `//`
// comment stays in it. No string of the UDL holds `//` or `/*`.
const UDL = UDL_FILE.replace(/\/\/.*$|\/\*[\s\S]*?\*\//gm, '');
const README = read('contracts/README.md');
const CONNECTIVITY_SPEC = read('docs/specs/connexite.md');
const TEXTS_FILE = read('strings/fr.json');
const TEXTS = JSON.parse(TEXTS_FILE);

// Members of Kotlin's Throwable that a field of an error would clash with, once UniFFI names it
// in lowerCamelCase (uniffi-rs #2938).
const THROWABLE = ['message', 'cause', 'localizedMessage', 'stackTrace', 'suppressed'];

// The members of a `name(type name, …)` list: [{ type, name }]. The name is the last word, and
// the type all before it (`optional string message` is a `message`).
const parameters = (list) =>
  list
    .split(',')
    .map((field) => field.trim())
    .filter(Boolean)
    .map((field) => {
      const [, type, name] = /^(.+?)\s+(\w+)$/s.exec(field) ?? [undefined, field, undefined];
      return { type, name };
    });

// Every interface of the UDL: [{ attributes, name, body }].
const interfaces = () =>
  [...UDL.matchAll(/(?:\[([^\]]*)\]\s*)?interface\s+(\w+)\s*\{([^}]*)\}\s*;/g)].map(([, attributes, name, body]) => ({
    attributes: attributes?.split(',').map((attribute) => attribute.trim()) ?? [],
    name,
    body,
  }));

// The members of each interface of the UDL whose attributes include Error:
// name → [{ name, fields: [{ type, name }] }].
function errors() {
  const found = new Map();
  for (const { attributes, name, body } of interfaces()) {
    if (!attributes.includes('Error')) continue;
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
  const [, body] = /namespace\s+\w+\s*\{([^}]*)\}\s*;/.exec(UDL);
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
  const [, body] = new RegExp(`dictionary\\s+${dictionary}\\s*\\{([^}]*)\\}\\s*;`).exec(UDL);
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
  const [, body] = new RegExp(`enum\\s+${enumeration}\\s*\\{([^}]*)\\}\\s*;`).exec(UDL);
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

// The start of a sentence, in a text.
const START = String.raw`(?:^|[.!?…:;—–]\s+)`;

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
  // Every interface is read, however it is spaced: one the test cannot read fails here.
  assert.equal(interfaces().length, [...UDL.matchAll(/\binterface\b/g)].length, 'an interface the test cannot read');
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
  // The type holds every version step 2 of the reading lets through, and the corpus pins the
  // largest one.
  const found = readExpanded().flatMap(({ expected }) => expected.found ?? []);
  assert.ok(found.includes(U32_MAX) && found.every((version) => version <= U32_MAX));
  assert.deepEqual(variants.get('UnsupportedVersion'), [{ type: unsigned(U32_MAX), name: 'found' }]);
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
  // The fingerprint of each version is a golden fixture, never edited once merged.
  assert.ok(!existsSync(at(`fixtures/golden/api-v${Number(version) + 1}.sha256`)), 'a newer API than the README says');
  const fingerprint = createHash('sha256').update(UDL.replace(/\s+/g, ' ').trim()).digest('hex');
  assert.equal(
    fingerprint,
    read(`fixtures/golden/api-v${version}.sha256`).trim(),
    'the API changed: give it a new version, its note, and its golden fingerprint',
  );
});

test('every text has a dotted lowercase key and a trimmed, non-empty value', () => {
  assert.ok(Object.keys(TEXTS).length > 0);
  for (const [key, value] of Object.entries(TEXTS)) {
    assert.match(key, /^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$/, key);
    assert.equal(typeof value, 'string', key);
    assert.notEqual(value.trim(), '', key);
    assert.equal(value, value.trim(), key);
    assert.equal(value, value.normalize('NFC'), key);
    // No control or invisible character, and no line or paragraph separator.
    assert.doesNotMatch(value, /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/u, key);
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
    // A meeting point is a rendez-vous, whoever speaks; at the start of a sentence, it is the
    // vous imperative of se rendre.
    assert.doesNotMatch(text, new RegExp(`${START}rendez-vous`, 'iu'), key);
    const value = text.replace(/(?<!\p{L})rendez-vous(?!\p{L})/giu, '');
    assert.doesNotMatch(value, /(?<!\p{L})(vous|votre|vos|vôtres?)(?!\p{L})/iu, key);
    // The vous imperatives that do not end in -ez; « les pistes dites noires » stays allowed.
    assert.doesNotMatch(value, new RegExp(`(?<!\\p{L})(faites|dites)-|${START}(faites|dites)(?!\\p{L})`, 'iu'), key);
    for (const [word] of value.matchAll(/(?<!\p{L})\p{L}*ez(?!\p{L})/giu)) {
      assert.ok(allowed.has(word.toLowerCase()), `${key}: ${word}`);
    }
  }
});

test('no sentence of the texts starts with an infinitive', () => {
  // French words that end in -er or -ir without being an infinitive.
  const nouns = new Set([
    'atelier', 'avenir', 'cher', 'clavier', 'comptoir', 'couloir', 'courrier', 'danger',
    'dernier', 'désir', 'dossier', 'escalier', 'espoir', 'fer', 'fichier', 'fier', 'février',
    'glacier', 'hier', 'hiver', 'janvier', 'léger', 'loisir', 'mer', 'miroir', 'noir', 'papier',
    'plaisir', 'premier', 'quartier', 'rocher', 'sentier', 'soir', 'super', 'tiroir', 'trottoir',
  ]);
  // Infinitives in -re, which nothing tells from the many nouns that end the same way.
  const verbs = new Set([
    'apprendre', 'attendre', 'comprendre', 'conduire', 'connaître', 'croire', 'descendre',
    'dire', 'décrire', 'entendre', 'faire', 'inscrire', 'joindre', 'lire', 'mettre', 'perdre',
    'permettre', 'prendre', 'redescendre', 'refaire', 'rejoindre', 'remettre', 'rendre',
    'reprendre', 'répondre', 'suivre', 'vivre', 'écrire', 'éteindre',
  ]);
  // The verb after a negation or a reflexive pronoun: « Ne pas déranger », « Se connecter ».
  const sentence = new RegExp(`${START}(?:ne\\s+(?:pas|plus|jamais)\\s+)?(?:se\\s+|s’)?(\\p{L}+)`, 'giu');
  for (const [key, value] of Object.entries(TEXTS)) {
    for (const [, word] of value.matchAll(sentence)) {
      const lower = word.toLowerCase();
      assert.ok(!/(er|ir)$/.test(lower) || nouns.has(lower), `${key}: ${word}`);
      assert.ok(!verbs.has(lower), `${key}: ${word}`);
    }
  }
});

test('the texts follow French typography: non-breaking spaces and the ’ apostrophe', () => {
  for (const [key, value] of Object.entries(TEXTS)) {
    assert.doesNotMatch(value, /(?<![\u00a0\u202f])[:;!?»]|«(?![\u00a0\u202f])/u, key);
    assert.doesNotMatch(value, /['‘´`ʼ′]/u, key);
  }
});

test('the variables of the texts are lowercase names in braces, each described in the README', () => {
  const described = new Map(table(README, '### Les variables').map(([name, meaning]) => [name, meaning]));
  const summary = new Map(fields('ResortSummary').map(({ type, name }) => [name, type]));
  // A function of the namespace fills a variable only if the app can call it with nothing and it
  // cannot fail.
  const calls = new Map(
    [...functions()]
      .filter(([, { attributes, args }]) => attributes.length === 0 && args.length === 0)
      .map(([name, { returns }]) => [name, returns]),
  );
  for (const [name, meaning] of described) {
    assert.match(name, /^\{[a-z][a-z0-9_]*\}$/, name);
    // A text or a whole number that is never null: anything else cannot fill a sentence.
    const [, field] = /`ResortSummary\.(\w+)`/.exec(meaning) ?? [];
    const [, call] = /`(\w+)\(\)`/.exec(meaning) ?? [];
    const type = field === undefined ? calls.get(call) : summary.get(field);
    assert.match(type ?? '', /^(string|[ui](8|16|32|64))$/, `${name}: ${meaning}`);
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
