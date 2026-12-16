// The reference resort (fixtures/pralouvet-1850): a bundle the reference reader reads, the
// summary the core must give for it, and its connectivity. The expected files are written by
// hand; this test computes the connectivity again from its spec (docs/specs/connexite.md).

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { SCHEMA, classify, compile, readJson, readText } from './lib/bundle.mjs';

const DIR = 'fixtures/pralouvet-1850';
// The bytes of the file as the core reads them, not a decoded copy.
const BYTES = readFileSync(new URL(`../../${DIR}/bundle.json`, import.meta.url));
const BUNDLE = readJson(`${DIR}/bundle.json`);
const SUMMARY = readJson(`${DIR}/expected/summary.json`);
const CONNECTIVITY = readJson(`${DIR}/expected/connectivity.json`);
// The UDL without its comments, in one pass, the leftmost winning.
const UDL = readText('contracts/schuss.udl').replace(/\/\/.*$|\/\*[\s\S]*?\*\//gm, '');

// The field names of a dictionary of the UDL, in order.
const names = (dictionary) =>
  new RegExp(`dictionary ${dictionary} \\{([^}]*)\\};`)
    .exec(UDL)[1]
    .split(';')
    .map((member) => member.trim())
    .filter(Boolean)
    .map((member) => member.split(/\s+/).at(-1));

// The strongly connected components of a directed graph (Tarjan): node → component number.
function components(nodes, arcs) {
  const next = new Map(nodes.map((node) => [node, []]));
  for (const [from, to] of arcs) next.get(from).push(to);
  const index = new Map();
  const low = new Map();
  const stack = [];
  const component = new Map();
  let counter = 0;
  let count = 0;
  const visit = (node) => {
    index.set(node, counter);
    low.set(node, counter);
    counter += 1;
    stack.push(node);
    for (const to of next.get(node)) {
      if (!index.has(to)) {
        visit(to);
        low.set(node, Math.min(low.get(node), low.get(to)));
      } else if (!component.has(to)) {
        low.set(node, Math.min(low.get(node), index.get(to)));
      }
    }
    if (low.get(node) === index.get(node)) {
      let member;
      do {
        member = stack.pop();
        component.set(member, count);
      } while (member !== node);
      count += 1;
    }
  };
  for (const node of nodes) if (!index.has(node)) visit(node);
  return component;
}

// The graph of the spec: downhill runs, connections, and lifts (both ways when they allow descent).
function graph(bundle) {
  const runs = bundle.runs.filter(({ kind }) => kind === 'downhill' || kind === 'connection');
  const arcs = runs.flatMap(({ segments }) => segments.map(({ from, to }) => [from, to]));
  for (const { from, to, allows_descent: descent } of bundle.lifts) {
    arcs.push([from, to]);
    if (descent) arcs.push([to, from]);
  }
  return { runs, arcs };
}

// What the spec says of each segment and lift.
function analyse(bundle) {
  const { runs, arcs } = graph(bundle);
  const component = components(
    bundle.nodes.map(({ id }) => id),
    arcs,
  );
  const lift = ({ from, to }) => component.get(from) === component.get(to);
  const areas = new Set(bundle.lifts.filter(lift).map(({ from }) => component.get(from)));
  const segment = ({ from, to }) => component.get(from) === component.get(to) && areas.has(component.get(from));
  const run = ({ segments }) => segments.every(segment);
  return { runs, component, areas, lift, segment, run };
}

// The parts of the graph with its arcs taken both ways: node → part number.
function parts(bundle) {
  const { arcs } = graph(bundle);
  const parent = new Map(bundle.nodes.map(({ id }) => [id, id]));
  const root = (node) => (parent.get(node) === node ? node : root(parent.get(node)));
  for (const [from, to] of arcs) parent.set(root(from), root(to));
  return new Map(bundle.nodes.map(({ id }) => [id, root(id)]));
}

// The horizontal distance between two [lon, lat] positions, in metres (equirectangular).
function metres([lon1, lat1], [lon2, lat2]) {
  const radians = Math.PI / 180;
  const x = (lon2 - lon1) * radians * Math.cos(((lat1 + lat2) / 2) * radians);
  const y = (lat2 - lat1) * radians;
  return 6_371_008.8 * Math.hypot(x, y);
}

const bytewise = (ids) => ids.toSorted((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));

function connectivity(bundle) {
  const { runs, areas, lift, run } = analyse(bundle);
  return {
    runs: runs.length,
    connected_runs: runs.filter(run).length,
    lifts: bundle.lifts.length,
    connected_lifts: bundle.lifts.filter(lift).length,
    areas: areas.size,
    unconnected_runs: bytewise(runs.filter((one) => !run(one)).map(({ id }) => id)),
    unconnected_lifts: bytewise(bundle.lifts.filter((one) => !lift(one)).map(({ id }) => id)),
  };
}

const find = (list, id) => {
  const found = list.find((item) => item.id === id);
  assert.ok(found, id);
  return found;
};
// The bundle with one change, made on a copy.
const changed = (change) => {
  const copy = structuredClone(BUNDLE);
  change(copy);
  return copy;
};

test('the reference resort is a bundle the reference reader reads, in France', () => {
  assert.deepEqual(classify(BYTES, compile(SCHEMA)), { ok: true });
  assert.equal(BUNDLE.resort.country, 'FR');
});

test('its expected summary gives the fields of the API, with the values of the bundle', () => {
  assert.deepEqual(Object.keys(SUMMARY), names('ResortSummary'));
  const {
    bbox: [west, south, east, north],
    ...resort
  } = BUNDLE.resort;
  assert.deepEqual(SUMMARY, {
    ...resort,
    bbox: { west, south, east, north },
    attribution: BUNDLE.attribution,
    runs: BUNDLE.runs.length,
    lifts: BUNDLE.lifts.length,
    pois: BUNDLE.pois.length,
  });
});

test('its expected connectivity gives the fields of the API, and follows the spec', () => {
  assert.deepEqual(Object.keys(CONNECTIVITY), names('Connectivity'));
  assert.deepEqual(connectivity(BUNDLE), CONNECTIVITY);
});

test('it holds a case of each criterion of the spec that a resort can show', () => {
  const { component, areas, lift, segment, run } = analyse(BUNDLE);
  const runs = (id) => find(BUNDLE.runs, id);
  const lifts = (id) => find(BUNDLE.lifts, id);

  // 1. La Sauvage: its first segment is connected, the second ends in a dead end.
  const sauvage = runs('r-sauvage').segments;
  assert.deepEqual(sauvage.map(segment), [true, false]);

  // 2. La Boucle and its climbing connection go round, and no lift brings a skier back into it.
  const loop = [runs('r-boucle'), runs('r-liaison-du-plateau')];
  const plateau = component.get('n-plateau-haut');
  assert.equal(component.get('n-plateau-bas'), plateau);
  assert.ok(!areas.has(plateau));
  assert.ok(loop.every((one) => !run(one)));

  // 3. The rope tow leaves that loop, and nothing brings a skier back from its top.
  const tow = lifts('l-fil-neige-du-plateau');
  assert.equal(component.get(tow.from), plateau);
  assert.ok(!lift(tow));

  // 4. In Les Bois, only the descent of chair lift D brings a skier back.
  const bois = [runs('r-sous-bois'), lifts('l-telesiege-du-bois'), lifts('l-teleski-du-bois')];
  assert.ok(run(bois[0]) && lift(bois[1]) && lift(bois[2]));
  const climbing = analyse(changed((copy) => (find(copy.lifts, 'l-telesiege-du-bois').allows_descent = false)));
  assert.ok(!climbing.run(bois[0]) && !climbing.lift(bois[1]) && !climbing.lift(bois[2]));

  // 6. The nordic Piste des Lacs closes the loop of La Sauvage, and changes nothing.
  assert.equal(runs('r-piste-des-lacs').kind, 'nordic');
  const counted = analyse(changed((copy) => (find(copy.runs, 'r-piste-des-lacs').kind = 'downhill')));
  assert.ok(counted.run(runs('r-sauvage')));

  // 7. Three areas: the main one, Les Marmottons and Les Bois. No run or lift goes between the
  // main area and Les Bois, either way.
  const islands = ['n-village', 'n-marmottons-bas', 'n-bois-bas'].map((node) => component.get(node));
  assert.equal(new Set(islands).size, 3);
  assert.deepEqual([...areas].sort(), islands.toSorted());
  const part = parts(BUNDLE);
  assert.notEqual(part.get('n-village'), part.get('n-bois-bas'));

  // Arcs between areas and lifts out of an area: Les Marmottons join the village one way, and
  // the carpet of Les Oursons leaves it for a dead end.
  const link = runs('r-raccord-des-marmottons').segments[0];
  assert.ok(areas.has(component.get(link.from)) && areas.has(component.get(link.to)));
  assert.ok(!segment(link));
  const carpet = lifts('l-tapis-des-oursons');
  assert.ok(areas.has(component.get(carpet.from)) && !lift(carpet));

  // 10, in part: the bundle does not list the unconnected runs in their expected order.
  const listed = BUNDLE.runs.map(({ id }) => id).filter((id) => CONNECTIVITY.unconnected_runs.includes(id));
  assert.notDeepEqual(listed, CONNECTIVITY.unconnected_runs);
});

test('its lines go the way their kind goes, and steeper as the difficulty rises', () => {
  const start = (line) => line[0][2];
  for (const { id, line } of BUNDLE.lifts) assert.ok(line.at(-1)[2] > start(line), `${id} climbs`);
  const slopes = new Map();
  for (const { id, kind, difficulty, segments } of BUNDLE.runs) {
    for (const { line } of segments) {
      if (kind === 'downhill') {
        for (const [index, position] of line.slice(1).entries()) {
          assert.ok(position[2] <= line[index][2], `${id} never climbs`);
        }
      }
      if (kind === 'connection') {
        assert.ok(Math.max(...line.map((position) => position[2])) - start(line) <= 30, `${id} climbs 30 m at most`);
      }
    }
    if (kind !== 'downhill') continue;
    const lines = segments.map(({ line }) => line);
    const drop = lines.reduce((sum, line) => sum + start(line) - line.at(-1)[2], 0);
    const along = (line) => line.slice(1).reduce((sum, position, index) => sum + metres(line[index], position), 0);
    const length = lines.reduce((sum, line) => sum + along(line), 0);
    slopes.set(difficulty, [...(slopes.get(difficulty) ?? []), drop / length]);
  }
  // Each European difficulty is steeper, on average, than every run of the one below.
  const levels = ['novice', 'easy', 'intermediate', 'advanced'].map((level) => slopes.get(level));
  assert.ok(levels.every((level) => level?.length > 0));
  for (const [index, level] of levels.slice(1).entries()) {
    assert.ok(Math.min(...level) > Math.max(...levels[index]), `${index + 1}: ${level} above ${levels[index]}`);
  }
});

test('it has one place of each kind', () => {
  const kinds = BUNDLE.pois.map(({ kind }) => kind);
  assert.deepEqual(kinds.toSorted(), SCHEMA.$defs.poi.properties.kind.enum.toSorted());
});
