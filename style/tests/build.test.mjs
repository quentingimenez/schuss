// What the build writes (build.mjs): the four styles and the review page, as committed, and the
// check that finds them missing or changed without writing over them.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { main, outputs } from '../build.mjs';
import { features } from '../features.mjs';

const STYLE = fileURLToPath(new URL('..', import.meta.url));
const NAMES = ['givre-light', 'givre-dark', 'poudreuse-light', 'poudreuse-dark'];
const PATHS = [...NAMES.map((name) => `dist/${name}.json`), 'review.html'];

test('the committed styles and review page are what the build writes', () => {
  const files = outputs();
  assert.deepEqual(Object.keys(files), PATHS);
  for (const [path, text] of Object.entries(files)) assert.equal(readFileSync(join(STYLE, path), 'utf8'), text, path);
});

test('the build writes the files, and --check finds one missing or changed without writing', () => {
  const dir = mkdtempSync(join(tmpdir(), 'schuss-style-'));
  const said = [];
  const run = (args) => main(args, { dir, log: (line) => said.push(line) });
  try {
    assert.equal(run(['--check']), 1);
    assert.equal(said.at(-1), `style: ${PATHS.join(', ')} not what the build writes: run npm --prefix style run build`);
    assert.throws(() => readFileSync(join(dir, 'review.html')), { code: 'ENOENT' });
    assert.equal(run([]), 0);
    for (const [path, text] of Object.entries(outputs())) assert.equal(readFileSync(join(dir, path), 'utf8'), text, path);
    assert.equal(run(['--check']), 0);
    assert.equal(said.at(-1), `style: ${PATHS.length} files up to date`);
    writeFileSync(join(dir, 'dist/poudreuse-dark.json'), '{}\n');
    assert.equal(run(['--check']), 1);
    assert.equal(said.at(-1), 'style: dist/poudreuse-dark.json not what the build writes: run npm --prefix style run build');
    assert.equal(readFileSync(join(dir, 'dist/poudreuse-dark.json'), 'utf8'), '{}\n');
    assert.equal(run(['--write']), 2);
    assert.equal(said.at(-1), 'usage: node build.mjs [--check]');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('the review page shows the four styles of dist/, as they are, on the reference resort', () => {
  const files = outputs();
  const page = files['review.html'];
  const bundle = JSON.parse(readFileSync(new URL('../../fixtures/pralouvet-1850/bundle.json', import.meta.url), 'utf8'));
  const [, json] = page.match(/<script type="application\/json" id="data">(.*?)<\/script>/s) ?? assert.fail('no data');
  assert.deepEqual(JSON.parse(json), {
    styles: Object.fromEntries(NAMES.map((name) => [name, JSON.parse(files[`dist/${name}.json`])])),
    features: features(bundle),
    bbox: bundle.resort.bbox,
    attribution: bundle.attribution,
  });
  assert.doesNotMatch(json, /</);
  for (const name of NAMES) assert.match(page, new RegExp(`<div class="map" id="${name}"></div>`));
});
