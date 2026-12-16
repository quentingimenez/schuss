// The reference resort (fixtures/pralouvet-1850): a bundle the reference reader reads, the
// summary the core must give for it, and its connectivity. The expected files are written by
// hand; this test computes the connectivity again from its spec (docs/specs/connexite.md).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { SCHEMA, classify, compile, readJson, readText } from './lib/bundle.mjs';

const DIR = 'fixtures/pralouvet-1850';
const BYTES = Buffer.from(readText(`${DIR}/bundle.json`));
const BUNDLE = readJson(`${DIR}/bundle.json`);
const SUMMARY = readJson(`${DIR}/expected/summary.json`);
const CONNECTIVITY = readJson(`${DIR}/expected/connectivity.json`);
const UDL = readText('contracts/schuss.udl').replace(/\/\/.*$/gm, '');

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

// The graph of the spec, and what it says of each segment and lift.
function analyse(bundle) {
  const runs = bundle.runs.filter(({ kind }) => kind === 'downhill' || kind === 'connection');
  const arcs = runs.flatMap(({ segments }) => segments.map(({ from, to }) => [from, to]));
  for (const { from, to, allows_descent: descent } of bundle.lifts) {
    arcs.push([from, to]);
    if (descent) arcs.push([to, from]);
  }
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

  // 2. La Boucle and its climbing connection go round with no lift.
  const loop = [runs('r-la-boucle'), runs('r-liaison-du-plateau')];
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

  // 7. Three areas: the main one, Les Marmottons and Les Bois.
  const parts = ['n-village', 'n-marmottons-bas', 'n-bois-bas'].map((node) => component.get(node));
  assert.equal(new Set(parts).size, 3);
  assert.deepEqual([...areas].sort(), parts.toSorted());
});
