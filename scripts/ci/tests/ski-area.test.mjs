// The extraction of one ski area from the exports of OpenSkiMap (scripts/ci/ski-area.mjs).
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { EXPORTS, belongsTo, collection, extract } from '../ski-area.mjs';

const SCRIPT = fileURLToPath(new URL('../ski-area.mjs', import.meta.url));
const HEADER = '{"type": "FeatureCollection", "features":[';
const area = (id) => ({ type: 'Feature', properties: { type: 'skiArea', id }, geometry: null });
const ref = (id) => ({ type: 'Feature', properties: { type: 'skiArea', id, name: id } });
const run = (name, ...areas) => ({
  type: 'Feature',
  properties: { type: 'run', name, skiAreas: areas.map(ref) },
  geometry: { type: 'LineString', coordinates: [[6.9, 45.25], [6.91, 45.24]] },
});
// The lines of an export: header, features with a comma but the last, footer.
const exported = (texts) => [HEADER, ...texts.map((t, i) => (i < texts.length - 1 ? `${t},` : t)), ']}'];
async function* lines(list) {
  yield* list;
}

test('a run or a lift belongs to the ski areas it names, a ski area to its own id', () => {
  assert.equal(belongsTo(run('a', 'vc'), 'vc'), true);
  assert.equal(belongsTo(run('b', 'other', 'vc'), 'vc'), true);
  assert.equal(belongsTo(run('c', 'other'), 'vc'), false);
  assert.equal(belongsTo(run('d'), 'vc'), false);
  assert.equal(belongsTo(area('vc'), 'vc'), true);
  assert.equal(belongsTo(area('other'), 'vc'), false);
  // A run does not belong to an area because its own id is that of the area.
  const tricky = run('e', 'other');
  tricky.properties.id = 'vc';
  assert.equal(belongsTo(tricky, 'vc'), false);
});

test('the features of the ski area keep their text, their order, and nothing else', async () => {
  // Number formats and key orders that a parse and a stringify would change.
  const kept1 = '{"geometry":{"coordinates":[[6.90,45.250],[6.9e0,4.524e1]],"type":"LineString"},"properties":{"type":"run","skiAreas":[{"properties":{"id":"vc"}}]},"type":"Feature"}';
  const other = JSON.stringify(run('x', 'other'));
  const kept2 = JSON.stringify(run('y', 'other', 'vc'));
  const none = JSON.stringify(run('z'));
  const found = await extract(lines(exported([kept1, other, kept2, none])), 'vc');
  assert.deepEqual(found, [kept1, kept2]);
});

test('the last feature, without its comma, and blank lines are read too', async () => {
  const last = JSON.stringify(run('last', 'vc'));
  assert.deepEqual(await extract(lines([HEADER, '', `${last}`, '', ']}']), 'vc'), [last]);
  assert.deepEqual(await extract(lines([HEADER, `  ${last} ,`, ']}']), 'vc'), [`${last} `.trim()]);
  assert.deepEqual(await extract(lines(exported([])), 'vc'), []);
});

test('a comma on its own line separates two features, as OpenSkiMap writes them', async () => {
  const a = JSON.stringify(run('a', 'vc'));
  const b = JSON.stringify(run('b', 'vc'));
  assert.deepEqual(await extract(lines([HEADER, a, ',', b, ']}']), 'vc'), [a, b]);
  assert.deepEqual(await extract(lines([HEADER, a, ' , ', b, ']}']), 'vc'), [a, b]);
});

test('the first and last lines of a collection are skipped whatever their spacing', async () => {
  const a = JSON.stringify(run('a', 'vc'));
  const spaced = ['{ "type" : "FeatureCollection" , "features" : [', `${a},`, ' ] } '];
  assert.deepEqual(await extract(lines(spaced), 'vc'), [a]);
});

test('a first or last line that holds more than its bracket is never skipped', async () => {
  const a = JSON.stringify(run('a', 'vc'));
  const refused = [
    [`{"type":"FeatureCollection","features":[${a},`, ']}'],
    [HEADER, `${a}]}`],
    [`x${HEADER}`, `${a}`, ']}'],
    [HEADER, `${a}`, ']} x'],
  ];
  for (const list of refused) {
    await assert.rejects(extract(lines(list), 'vc'), /^Error: line \d: not a feature/, list.join('|'));
  }
});

test('a line that is not a feature stops the extraction and is named', async () => {
  await assert.rejects(extract(lines([HEADER, '{"type":"Feat', ']}']), 'vc'), /^Error: line 2: not a feature: /);
  await assert.rejects(extract(lines([HEADER, '{"type":"FeatureCollection"},', ']}']), 'vc'), /^Error: line 2: not a feature$/);
  await assert.rejects(extract(lines(['null']), 'vc'), /^Error: line 1: not a feature$/);
  await assert.rejects(extract(lines(['[', ']']), 'vc'), /^Error: line 1: not a feature: /);
});

test('a collection holds its features one per line, and extracting it again changes nothing', async () => {
  const a = JSON.stringify(run('a', 'vc'));
  const b = JSON.stringify(run('b', 'vc'));
  const text = collection([a, b]);
  assert.equal(text, `{"type":"FeatureCollection","features":[\n${a},\n${b}\n]}\n`);
  assert.deepEqual(JSON.parse(text).features, [JSON.parse(a), JSON.parse(b)]);
  assert.equal(collection([]), '{"type":"FeatureCollection","features":[\n]}\n');
  assert.deepEqual(JSON.parse(collection([])).features, []);
  assert.deepEqual(await extract(lines(text.split('\n')), 'vc'), [a, b]);
});

test('the command writes the ski area, its runs and its lifts, and refuses an unknown area', () => {
  const dir = mkdtempSync(join(tmpdir(), 'ski-area-'));
  try {
    const exports = join(dir, 'exports');
    const out = join(dir, 'out', 'val-cenis');
    mkdirSync(exports);
    const vc = JSON.stringify(area('vc'));
    const lift = JSON.stringify({ ...run('l', 'vc'), properties: { type: 'lift', skiAreas: [ref('vc')] } });
    writeFileSync(join(exports, 'ski_areas.geojson'), `${exported([JSON.stringify(area('o')), vc]).join('\n')}\n`);
    const runs = [JSON.stringify(run('r', 'vc')), JSON.stringify(run('s', 'o')), JSON.stringify(run('t', 'vc'))];
    writeFileSync(join(exports, 'runs.geojson'), `${exported(runs).join('\n')}\n`);
    writeFileSync(join(exports, 'lifts.geojson'), `${exported([lift]).join('\n')}\n`);
    const said = execFileSync(process.execPath, [SCRIPT, exports, 'vc', out], { encoding: 'utf8' });
    assert.equal(said, 'ski_areas: 1\nruns: 2\nlifts: 1\n');
    assert.deepEqual(EXPORTS, ['ski_areas', 'runs', 'lifts']);
    assert.equal(readFileSync(join(out, 'ski_areas.geojson'), 'utf8'), collection([vc]));
    assert.equal(readFileSync(join(out, 'runs.geojson'), 'utf8'), collection([runs[0], runs[2]]));
    assert.equal(readFileSync(join(out, 'lifts.geojson'), 'utf8'), collection([lift]));
    assert.throws(
      () => execFileSync(process.execPath, [SCRIPT, exports, 'nope', join(dir, 'none')], { stdio: 'pipe' }),
      (error) => /^Error: 0 ski areas have the id nope$/m.test(String(error.stderr)),
    );
    assert.throws(
      () => execFileSync(process.execPath, [SCRIPT, exports, 'vc'], { stdio: 'pipe' }),
      (error) => /^Error: usage: ski-area\.mjs <exports> <ski area id> <output>$/m.test(String(error.stderr)),
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
