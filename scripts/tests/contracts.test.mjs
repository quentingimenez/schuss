// The contracts between lanes: the bundle schema, the reference resort and the French texts.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
const RESORT = 'fixtures/pralouvet-1850/';

function readJson(path) {
  return JSON.parse(readFileSync(ROOT + path, 'utf8'));
}

const SCHEMA = readJson('contracts/bundle.schema.json');
const BUNDLE = readJson(`${RESORT}bundle.json`);
const TEXTS = readJson('strings/fr.json');

// Strict: an unknown keyword or format in the schema is an error, not a silent pass.
const ajv = new Ajv2020({ strict: true, allowUnionTypes: true, allErrors: true });
addFormats(ajv);
const validate = ajv.compile(SCHEMA);

function errors(data) {
  return validate(data) ? [] : validate.errors.map((error) => `${error.instancePath} ${error.message}`);
}

// A copy of the reference resort with one change.
function variant(change) {
  const copy = structuredClone(BUNDLE);
  change(copy);
  return copy;
}

test('the reference resort follows the bundle schema', () => {
  assert.deepEqual(errors(BUNDLE), []);
});

test('the bundle schema refuses what a reader could not read', () => {
  const cases = {
    'another format version': (b) => {
      b.format_version = 1;
    },
    'a lowercase country code': (b) => {
      b.resort.country = 'fr';
    },
    'no emergency number': (b) => {
      delete b.resort.emergency_number;
    },
    'an unknown difficulty convention': (b) => {
      b.resort.difficulty_convention = 'france';
    },
    'a colour for a difficulty': (b) => {
      b.runs[0].difficulty = 'blue';
    },
    'an unknown run kind': (b) => {
      b.runs[0].kind = 'slalom';
    },
    'a run without segments': (b) => {
      b.runs[0].segments = [];
    },
    'an unknown lift kind': (b) => {
      b.lifts[0].kind = 'teleporter';
    },
    'a lift without allows_descent': (b) => {
      delete b.lifts[0].allows_descent;
    },
    'an unknown place kind': (b) => {
      b.pois[0].kind = 'casino';
    },
    'a field the format does not have': (b) => {
      b.runs[0].colour = 'blue';
    },
    'a line of one position': (b) => {
      b.lifts[0].line = [b.lifts[0].line[0]];
    },
    'a latitude past the pole': (b) => {
      b.nodes[0].lat = 91;
    },
    'a position without elevation': (b) => {
      b.lifts[0].line[0] = b.lifts[0].line[0].slice(0, 2);
    },
    'an id with capitals': (b) => {
      b.nodes[0].id = 'N-Village';
    },
    'a date that is not a date': (b) => {
      b.generated_at = 'yesterday';
    },
  };
  for (const [name, change] of Object.entries(cases)) {
    assert.notDeepEqual(errors(variant(change)), [], name);
  }
});

test('the bundle schema takes tiles, and a bundle without them', () => {
  const tiles = { path: 'tiles.pmtiles', bytes: 1, sha256: 'a'.repeat(64), min_zoom: 10, max_zoom: 16 };

  assert.deepEqual(
    errors(
      variant((b) => {
        b.tiles = tiles;
      }),
    ),
    [],
  );
  assert.equal('tiles' in BUNDLE, false);
});

test('the reference resort has unique ids in each list', () => {
  for (const list of ['nodes', 'runs', 'lifts', 'pois']) {
    const ids = BUNDLE[list].map((item) => item.id);
    assert.equal(new Set(ids).size, ids.length, list);
  }
});

test('every line of the reference resort starts and ends on its nodes', () => {
  const nodes = new Map(BUNDLE.nodes.map((node) => [node.id, node]));
  const edges = [...BUNDLE.runs.flatMap((run) => run.segments), ...BUNDLE.lifts];
  for (const { from, to, line } of edges) {
    for (const [id, position] of [
      [from, line[0]],
      [to, line.at(-1)],
    ]) {
      const node = nodes.get(id);
      assert.ok(node, `missing node ${id}`);
      assert.deepEqual(position, [node.lon, node.lat, node.ele], id);
    }
  }
  for (const poi of BUNDLE.pois.filter((item) => item.node !== null)) {
    assert.ok(nodes.has(poi.node), poi.id);
  }
});

test('the runs of the reference resort go down and its lifts go up', () => {
  const climbs = (line) => line.slice(1).map((position, i) => position[2] - line[i][2]);
  for (const run of BUNDLE.runs) {
    for (const segment of run.segments) {
      assert.ok(
        climbs(segment.line).every((climb) => climb < 0),
        run.id,
      );
    }
  }
  for (const lift of BUNDLE.lifts) {
    assert.ok(
      climbs(lift.line).every((climb) => climb > 0),
      lift.id,
    );
  }
});

test('the bbox of the reference resort is the tightest box around all of it', () => {
  const points = [
    ...BUNDLE.nodes.map((node) => [node.lon, node.lat]),
    ...BUNDLE.runs.flatMap((run) => run.segments.flatMap((segment) => segment.line)),
    ...BUNDLE.lifts.flatMap((lift) => lift.line),
    ...BUNDLE.pois.map((poi) => [poi.lon, poi.lat]),
  ];
  const lons = points.map((point) => point[0]);
  const lats = points.map((point) => point[1]);

  assert.deepEqual(BUNDLE.resort.bbox, [Math.min(...lons), Math.min(...lats), Math.max(...lons), Math.max(...lats)]);
});

test('the expected summary counts the reference resort', () => {
  const { resort, runs, lifts, pois } = BUNDLE;

  assert.deepEqual(readJson(`${RESORT}expected/summary.json`), {
    id: resort.id,
    name: resort.name,
    country: resort.country,
    runs: runs.length,
    lifts: lifts.length,
    pois: pois.length,
  });
});

test('the expected connectivity adds up and names sorted, existing elements', () => {
  const expected = readJson(`${RESORT}expected/connectivity.json`);
  const checks = [
    ['runs', 'connected_runs', 'unconnected_runs'],
    ['lifts', 'connected_lifts', 'unconnected_lifts'],
  ];
  for (const [list, connected, unconnected] of checks) {
    const ids = new Set(BUNDLE[list].map((item) => item.id));
    assert.equal(expected[list], ids.size, list);
    assert.equal(expected[connected] + expected[unconnected].length, ids.size, list);
    assert.deepEqual(expected[unconnected], [...expected[unconnected]].sort(), list);
    for (const id of expected[unconnected]) assert.ok(ids.has(id), id);
  }
});

test('every text has a dotted lowercase key and a trimmed, non-empty value', () => {
  for (const [key, value] of Object.entries(TEXTS)) {
    assert.match(key, /^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$/, key);
    assert.equal(typeof value, 'string', key);
    assert.notEqual(value.trim(), '', key);
    assert.equal(value, value.trim(), key);
  }
});

test('the texts say tu, never vous', () => {
  for (const [key, value] of Object.entries(TEXTS)) {
    assert.doesNotMatch(value, /(^|[^\p{L}])(vous|votre|vos)([^\p{L}]|$)/iu, key);
  }
});

test('the variables of the texts are lowercase names in braces', () => {
  for (const [key, value] of Object.entries(TEXTS)) {
    for (const variable of value.match(/\{[^}]*\}?/g) ?? []) {
      assert.match(variable, /^\{[a-z][a-z0-9_]*\}$/, key);
    }
  }
});
