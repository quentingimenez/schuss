// The reference reader of the bundle format, in JavaScript. The core's `open_bundle` must read
// every case of fixtures/minimal/cases.json the same way (contracts/README.md).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';

import { applyPatch, parseStrict } from './json.mjs';

const ROOT = fileURLToPath(new URL('../../../', import.meta.url));

export function readJson(path) {
  return parseStrict(readFileSync(ROOT + path, 'utf8'));
}

export const SCHEMA = readJson('contracts/bundle.schema.json');
export const CORPUS = readJson('fixtures/minimal/cases.json');
export const BASE = readJson(`fixtures/minimal/${CORPUS.base}`);

const FORMAT = 'schuss.bundle';
const VERSION = 1;
const U32_MAX = 4294967295;

// Strict for the real schema: an unknown keyword or format is an error, not a silent pass.
export function compile(schema, { strict = true } = {}) {
  const ajv = new Ajv2020({ strict, allowUnionTypes: true, allErrors: true });
  addFormats(ajv);
  return ajv.compile(schema);
}

const malformed = (reason) => ({ error: 'Malformed', reason });

// Reads the text of a bundle file in the order the core does: JSON, then the format and its
// version, then the schema, then the rules between fields.
export function classify(text, validate) {
  let data;
  try {
    data = parseStrict(text);
  } catch (error) {
    return malformed(error.message);
  }
  if (data === null || typeof data !== 'object' || Array.isArray(data) || data.format !== FORMAT) {
    return malformed('not a Schuss bundle');
  }
  const version = data.format_version;
  if (!Number.isInteger(version) || version < 0 || version > U32_MAX) {
    return malformed('format_version is not an integer from 0 to 4294967295');
  }
  if (version !== VERSION) return { error: 'UnsupportedVersion', found: version };
  if (!validate(data)) {
    return malformed(validate.errors.map((error) => `${error.instancePath} ${error.message}`).join('; '));
  }
  const reason = inconsistency(data);
  return reason === null ? { ok: true } : { error: 'Inconsistent', reason };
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

const OK = { ok: true };
const MALFORMED = { error: 'Malformed' };
const INCONSISTENT = { error: 'Inconsistent' };

// Every case of a corpus: { group, name, text, expected }, `expected` without a reason.
export function cases(base, corpus) {
  const all = [];
  const push = (group, name, expected, document) =>
    all.push({ group, name, expected, text: JSON.stringify(document) });
  const replace = (path, value) => applyPatch(base, [{ op: 'replace', path, value }]);

  for (const [path, values] of Object.entries(corpus.valid)) {
    for (const value of values) push('valid', `${path} = ${JSON.stringify(value)}`, OK, replace(path, value));
  }
  for (const [path, values] of Object.entries(corpus.malformed)) {
    for (const value of values) {
      push('malformed', `${path} = ${JSON.stringify(value)}`, MALFORMED, replace(path, value));
    }
  }
  for (const [path, keys] of Object.entries(corpus.required)) {
    for (const key of keys) {
      push('malformed', `without ${path}/${key}`, MALFORMED, applyPatch(base, [{ op: 'remove', path: `${path}/${key}` }]));
    }
  }
  for (const path of corpus.closed) {
    const patch = [{ op: 'add', path: `${path}/unknown`, value: 0 }];
    push('malformed', `${path}/unknown added`, MALFORMED, applyPatch(base, patch));
  }
  for (const text of corpus.malformed_documents) {
    all.push({ group: 'malformed', name: JSON.stringify(text), expected: MALFORMED, text });
  }
  for (const { text, patch, found } of corpus.unsupported_versions) {
    const expected = { error: 'UnsupportedVersion', found };
    if (text === undefined) push('unsupported', `the bundle as version ${found}`, expected, applyPatch(base, patch));
    else all.push({ group: 'unsupported', name: text, expected, text });
  }
  for (const { name, patch } of corpus.inconsistent) push('inconsistent', name, INCONSISTENT, applyPatch(base, patch));
  for (const { name, patch } of corpus.valid_patches) push('valid', name, OK, applyPatch(base, patch));
  return all;
}
