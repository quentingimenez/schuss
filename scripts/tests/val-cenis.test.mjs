// The extract of Val Cenis, the real test station (fixtures/val-cenis, decision 0015): what its
// README says of it holds, and the extraction gives its files back byte for byte.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

import { EXPORTS, belongsTo, collection, extract } from '../ci/ski-area.mjs';

const DIR = new URL('../../fixtures/val-cenis/', import.meta.url);
const README = readFileSync(new URL('README.md', DIR), 'utf8');
const text = (name) => readFileSync(new URL(`${name}.geojson`, DIR), 'utf8');
async function* lines(list) {
  yield* list;
}

// The row of the README's table for one file: its id (first column) and its count (last).
function row(name) {
  const line = README.split('\n').find((l) => l.startsWith(`| \`${name}.geojson\` |`));
  assert.ok(line, `no row for ${name}.geojson in the README`);
  const cells = line.split('|').map((c) => c.trim());
  return { content: cells[2], count: Number(cells[3]) };
}
const [, ID] = /`([0-9a-f]{40})`/.exec(row('ski_areas').content) ?? [];

test('the README names the ski area of the extract', () => {
  assert.match(ID ?? '', /^[0-9a-f]{40}$/);
  assert.ok(README.includes(`ski-area.mjs <dossier des exports> ${ID} fixtures/val-cenis`));
});

test('each file is the collection that the extraction of its own features gives back', async () => {
  for (const name of EXPORTS) {
    const written = text(name);
    const features = await extract(lines(written.split('\n')), ID);
    assert.equal(collection(features), written, name);
  }
});

test('the ski area is alone in its file, and every run and lift names it', () => {
  const [area, ...others] = JSON.parse(text('ski_areas')).features;
  assert.deepEqual(others, []);
  assert.equal(area.properties.type, 'skiArea');
  assert.equal(area.properties.id, ID);
  for (const name of ['runs', 'lifts']) {
    for (const feature of JSON.parse(text(name)).features) {
      assert.equal(feature.properties.type, name === 'runs' ? 'run' : 'lift');
      assert.ok(belongsTo(feature, ID), `${name}: ${feature.properties.id}`);
    }
  }
});

test('the counts of the README are those of the files', () => {
  for (const name of EXPORTS) {
    assert.equal(JSON.parse(text(name)).features.length, row(name).count, name);
  }
});

test('the README gives the date and the SHA-256 of each source export', () => {
  for (const name of EXPORTS) {
    const source = README.split('\n').find((l) => l.includes(`/geojson/${name}.geojson\` |`));
    assert.ok(source, `no source row for ${name}`);
    assert.match(source, /\| \d{1,2} \S+ \d{4}, \d{2}:\d{2}:\d{2} UTC \| `[0-9a-f]{64}` \|$/, name);
  }
});
