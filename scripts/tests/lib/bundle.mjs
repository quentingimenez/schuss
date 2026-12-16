// The reference reader of the bundle format, in JavaScript, and the case corpus it is checked
// against. The core's `open_bundle` must read every case of fixtures/minimal/corpus.jsonl the
// same way (contracts/README.md).

import { readFileSync } from 'node:fs';

import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';

import { applyPatch, parseStrict, readContractJson } from './json.mjs';

const ROOT = new URL('../../../', import.meta.url);

export const readText = (path) => readFileSync(new URL(path, ROOT), 'utf8');
export const readJson = (path) => parseStrict(readText(path));

export const SCHEMA = readJson('contracts/bundle.schema.json');
export const CORPUS = readJson('fixtures/minimal/cases.json');
export const BASE_TEXT = readText(`fixtures/minimal/${CORPUS.base}`);
export const BASE = parseStrict(BASE_TEXT);
export const EXPANDED_PATH = 'fixtures/minimal/corpus.jsonl';

const FORMAT = 'schuss.bundle';
const VERSION = 1;
export const U32_MAX = 4294967295;
// An integer as the contract writes it: digits only, no fraction, no exponent, no -0.
const INTEGER = /^(0|-?[1-9]\d*)$/;

// Strict for the real schema: an unknown keyword or format is an error, not a silent pass.
export function compile(schema, { strict = true } = {}) {
  const ajv = new Ajv2020({ strict, allowUnionTypes: true, allErrors: true });
  addFormats(ajv);
  ajv.addFormat('date-time', { type: 'string', validate: dayExists });
  return ajv.compile(schema);
}

// `format: date-time` as contracts/README.md reads it: the pattern of the schema gives the syntax,
// seconds from 00 to 59 included, and the format adds that the day exists. ajv-formats reads the
// seconds as a number, so that 59.999999999999999999 rounds to 60: refused at 10:00, and taken
// for a leap second at 23:59.
function dayExists(text) {
  const [year, month, day] = text.slice(0, 10).split('-').map(Number);
  return day <= daysIn(year, month);
}

function daysIn(year, month) {
  if (month === 2) return (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0 ? 29 : 28;
  return [4, 6, 9, 11].includes(month) ? 30 : 31;
}

const malformed = (reason) => ({ error: 'Malformed', reason });

// Step 1 of the reading: the bytes as JSON, or the reason they are not.
export function read(bytes) {
  try {
    return readContractJson(bytes);
  } catch (error) {
    return { error: error.message };
  }
}

// Reads a bundle file in the order of contracts/README.md: JSON, the format, its version, the
// schema, then the rules between fields. `validate` is the compiled schema.
export function classify(bytes, validate) {
  return judge(read(bytes), validate);
}

// The rest of the reading, from what `read` gave.
export function judge({ value: data, numbers, error }, validate) {
  if (error !== undefined) return malformed(error);
  if (data === null || typeof data !== 'object' || Array.isArray(data) || data.format !== FORMAT) {
    return malformed('not a Schuss bundle');
  }
  const version = numbers.get('/format_version') ?? '';
  if (!/^(0|[1-9]\d*)$/.test(version) || Number(version) > U32_MAX) {
    return malformed('format_version is not an integer from 0 to 4294967295, written with digits only');
  }
  if (Number(version) !== VERSION) return { error: 'UnsupportedVersion', found: Number(version) };
  if (!validate(data)) {
    return malformed(validate.errors.map((error) => `${error.instancePath} ${error.message}`).join('; '));
  }
  for (const pointer of integers(validate.schema, validate.schema, data, '')) {
    if (!INTEGER.test(numbers.get(pointer))) return malformed(`${pointer} is an integer written ${numbers.get(pointer)}`);
  }
  const reason = inconsistency(data);
  return reason === null ? { ok: true } : { error: 'Inconsistent', reason };
}

// The JSON pointers of `data` where `schema` asks for an integer.
function* integers(root, schema, data, pointer) {
  if (schema.$ref) yield* integers(root, root.$defs[schema.$ref.split('/').at(-1)], data, pointer);
  if ([schema.type].flat().includes('integer') && typeof data === 'number') yield pointer;
  for (const alternative of schema.anyOf ?? []) yield* integers(root, alternative, data, pointer);
  if (Array.isArray(data)) {
    for (const [i, item] of data.entries()) {
      const child = schema.prefixItems?.[i] ?? schema.items;
      if (child) yield* integers(root, child, item, `${pointer}/${i}`);
    }
  } else if (data !== null && typeof data === 'object') {
    for (const [key, child] of Object.entries(schema.properties ?? {})) {
      if (Object.hasOwn(data, key)) yield* integers(root, child, data[key], `${pointer}/${key}`);
    }
  }
}

const samePosition = (a, b) => a.length === b.length && a.every((value, i) => value === b[i]);

// The first rule a bundle that follows the schema breaks, or null (contracts/README.md).
export function inconsistency(bundle) {
  for (const list of ['nodes', 'runs', 'lifts', 'pois']) {
    const seen = new Set();
    for (const { id } of bundle[list]) {
      if (seen.has(id)) return `${list}: ${id} twice`;
      seen.add(id);
    }
  }
  const nodes = new Map(bundle.nodes.map((node) => [node.id, [node.lon, node.lat, node.ele]]));
  const edges = [
    ...bundle.runs.flatMap((run) => run.segments.map((segment) => [run.id, segment])),
    ...bundle.lifts.map((lift) => [lift.id, lift]),
  ];
  for (const [id, { from, to, line }] of edges) {
    for (const [end, position] of [
      [from, line[0]],
      [to, line.at(-1)],
    ]) {
      if (!nodes.has(end)) return `${id}: no node ${end}`;
      if (!samePosition(nodes.get(end), position)) return `${id}: its line is not on node ${end}`;
    }
  }
  for (const lift of bundle.lifts) {
    if (lift.from === lift.to) return `${lift.id}: goes from ${lift.from} to itself`;
  }
  for (const poi of bundle.pois) {
    if (poi.node !== null && !nodes.has(poi.node)) return `${poi.id}: no node ${poi.node}`;
  }
  const [west, south, east, north] = bundle.resort.bbox;
  if (west > east || south > north) return 'the bbox is inverted';
  const points = [
    ...nodes.values(),
    ...edges.flatMap(([, edge]) => edge.line),
    ...bundle.pois.map((poi) => [poi.lon, poi.lat]),
  ];
  for (const [lon, lat] of points) {
    if (lon < west || lon > east || lat < south || lat > north) return `the bbox leaves out ${lon}, ${lat}`;
  }
  if (bundle.tiles !== null && bundle.tiles.min_zoom > bundle.tiles.max_zoom) {
    return 'tiles: min_zoom above max_zoom';
  }
  return null;
}

const EXPECTED = {
  ok: { ok: true },
  Malformed: { error: 'Malformed' },
  Inconsistent: { error: 'Inconsistent' },
};
const GROUP = { ok: 'valid', Malformed: 'malformed', Inconsistent: 'inconsistent' };

// Applies text edits to the base file: each `replace` must occur exactly `count` times (1 by
// default), so that a typo fails instead of testing nothing.
function edit(text, edits) {
  return edits.reduce((result, { replace, with: by, count = 1 }) => {
    const found = result.split(replace).length - 1;
    if (found !== count) throw new Error(`${JSON.stringify(replace)} occurs ${found} times, not ${count}`);
    return result.replaceAll(replace, by);
  }, text);
}

// Every case of a corpus: { group, name, expected, bytes }, `expected` without a reason.
export function cases(base, baseText, corpus) {
  const all = [];
  const text = (group, name, expected, value) => all.push({ group, name, expected, bytes: Buffer.from(value) });
  const json = (group, name, expected, document) => text(group, name, expected, JSON.stringify(document));
  const replace = (path, value) => applyPatch(base, [{ op: 'replace', path, value }]);

  for (const [path, values] of Object.entries(corpus.valid)) {
    for (const value of values) json('valid', `${path} = ${JSON.stringify(value)}`, EXPECTED.ok, replace(path, value));
  }
  for (const [path, values] of Object.entries(corpus.malformed)) {
    for (const value of values) {
      json('malformed', `${path} = ${JSON.stringify(value)}`, EXPECTED.Malformed, replace(path, value));
    }
  }
  for (const [path, keys] of Object.entries(corpus.required)) {
    for (const key of keys) {
      const patch = [{ op: 'remove', path: `${path}/${key}` }];
      json('malformed', `without ${path}/${key}`, EXPECTED.Malformed, applyPatch(base, patch));
    }
  }
  for (const path of corpus.closed) {
    const patch = [{ op: 'add', path: `${path}/unknown`, value: 0 }];
    json('malformed', `${path}/unknown added`, EXPECTED.Malformed, applyPatch(base, patch));
  }
  for (const document of corpus.malformed_documents) {
    text('malformed', JSON.stringify(document), EXPECTED.Malformed, document);
  }
  for (const { name, base64 } of corpus.malformed_bytes) {
    all.push({ group: 'malformed', name, expected: EXPECTED.Malformed, bytes: Buffer.from(base64, 'base64') });
  }
  for (const { text: document, patch, found } of corpus.unsupported_versions) {
    const expected = { error: 'UnsupportedVersion', found };
    if (document === undefined) json('unsupported', `the bundle as version ${found}`, expected, applyPatch(base, patch));
    else text('unsupported', document.length > 80 ? `${document.slice(0, 77)}...` : document, expected, document);
  }
  for (const { name, patch } of corpus.inconsistent) json('inconsistent', name, EXPECTED.Inconsistent, applyPatch(base, patch));
  for (const { name, patch } of corpus.valid_patches) json('valid', name, EXPECTED.ok, applyPatch(base, patch));
  for (const { name, edits, expected } of corpus.text_edits) {
    text(GROUP[expected], name, EXPECTED[expected], edit(baseText, edits));
  }
  return all;
}

// The expanded corpus, one case a line: the file the core reads.
export function render(all) {
  return all
    .map(({ group, name, expected, bytes }) => {
      const text = new TextDecoder('utf-8', { ignoreBOM: true }).decode(bytes);
      const content = Buffer.from(text).equals(bytes) ? { text } : { base64: bytes.toString('base64') };
      return `${JSON.stringify({ group, name, expected, ...content })}\n`;
    })
    .join('');
}

// The expanded corpus as the core reads it.
export function readExpanded() {
  return readText(EXPANDED_PATH)
    .split('\n')
    .filter(Boolean)
    .map((line) => {
      const { group, name, expected, text, base64 } = JSON.parse(line);
      return { group, name, expected, bytes: text === undefined ? Buffer.from(base64, 'base64') : Buffer.from(text) };
    });
}
