// What the build writes (build.mjs): the four styles and the review page, as committed, and the
// check that finds them missing or changed without writing over them.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { main, outputs } from '../build.mjs';
import { features } from '../features.mjs';
import { review } from '../review.mjs';
import { legend, palettes } from '../style.mjs';

const STYLE = fileURLToPath(new URL('..', import.meta.url));
const NAMES = ['givre-light', 'givre-dark', 'poudreuse-light', 'poudreuse-dark'];
const PATHS = [...NAMES.map((name) => `dist/${name}.json`), 'review.html'];
const BUILD = join(STYLE, 'build.mjs');
const USAGE = 'usage: node build.mjs [--check] [dir]';
const STALE = (paths) => `style: ${paths.join(', ')} not what the build writes: run npm --prefix style run build`;

// Runs the command line in an empty temporary directory, and gives what it did there.
function command(args) {
  const cwd = mkdtempSync(join(tmpdir(), 'schuss-style-'));
  try {
    const result = spawnSync(process.execPath, args, { cwd, encoding: 'utf8' });
    return [result.status, result.stdout, result.stderr, readdirSync(cwd)];
  } finally {
    rmSync(cwd, { recursive: true, force: true });
  }
}

// The review page is compared byte for byte by the style-dist stage only: while Stryker runs in
// place, it writes `// @ts-nocheck` into the scripts of every HTML file (its disableTypeChecks).
test('the committed styles are what the build writes', () => {
  const files = outputs();
  assert.deepEqual(Object.keys(files), PATHS);
  for (const path of PATHS.slice(0, 4)) assert.equal(readFileSync(join(STYLE, path), 'utf8'), files[path], path);
});

test('the build writes the files to a directory, and --check finds one missing or changed without writing', () => {
  const dir = mkdtempSync(join(tmpdir(), 'schuss-style-'));
  const said = [];
  const run = (args) => main(args, { log: (line) => said.push(line) });
  try {
    assert.equal(run(['--check', dir]), 1);
    assert.equal(said.at(-1), STALE(PATHS));
    assert.deepEqual(readdirSync(dir), []);
    assert.equal(run([dir]), 0);
    assert.equal(said.at(-1), `style: ${PATHS.length} files written`);
    for (const [path, text] of Object.entries(outputs())) assert.equal(readFileSync(join(dir, path), 'utf8'), text, path);
    assert.equal(run([dir]), 0);
    assert.equal(run(['--check', dir]), 0);
    assert.equal(said.at(-1), `style: ${PATHS.length} files up to date`);
    writeFileSync(join(dir, 'dist/poudreuse-dark.json'), '{}\n');
    assert.equal(run(['--check', dir]), 1);
    assert.equal(said.at(-1), STALE(['dist/poudreuse-dark.json']));
    assert.equal(readFileSync(join(dir, 'dist/poudreuse-dark.json'), 'utf8'), '{}\n');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('the command line refuses an argument it does not know, with its usage, and writes nothing', () => {
  for (const args of [['--write'], ['-c'], ['--check', '--x'], ['a', 'b'], ['--check', 'a', 'b'], ['a', '--check']]) {
    assert.deepEqual(command([BUILD, ...args]), [2, `${USAGE}\n`, '', []], args.join(' '));
  }
});

test('the command line exits with the verdict of the check', () => {
  const none = join(mkdtempSync(join(tmpdir(), 'schuss-style-')), 'none');
  try {
    assert.deepEqual(command([BUILD, '--check', none]), [1, `${STALE(PATHS)}\n`, '', []]);
  } finally {
    rmSync(dirname(none), { recursive: true, force: true });
  }
});

test('importing the build runs nothing', () => {
  const script = 'await import(process.argv[1]);';
  assert.deepEqual(command(['--input-type=module', '-e', script, pathToFileURL(BUILD).href, '--write']), [0, '', '', []]);
});

test('the review page shows the four styles of dist/, as they are, on the reference resort, each with its legend', () => {
  const files = outputs();
  const page = files['review.html'];
  const bundle = JSON.parse(readFileSync(new URL('../../fixtures/pralouvet-1850/bundle.json', import.meta.url), 'utf8'));
  const found = palettes(readFileSync(new URL('../../design/dist/schuss-theme.css', import.meta.url), 'utf8'));
  const [, json] = page.match(/<script type="application\/json" id="data">(.*?)<\/script>/s) ?? assert.fail('no data');
  assert.equal(bundle.resort.difficulty_convention, 'europe');
  assert.deepEqual(JSON.parse(json), {
    styles: Object.fromEntries(NAMES.map((name) => [name, JSON.parse(files[`dist/${name}.json`])])),
    features: features(bundle),
    bbox: bundle.resort.bbox,
    attribution: bundle.attribution,
    // The legend of the convention of the resort, in the palette of each map.
    legends: Object.fromEntries(NAMES.map((name) => [name, legend(name.split('-')[1], found[name], 'europe')])),
  });
  const captions = ['Givre clair', 'Givre sombre', 'Poudreuse clair', 'Poudreuse sombre'];
  const maps = NAMES.map((name, index) => `<figure><figcaption>${captions[index]}</figcaption><div class="map" id="${name}"></div></figure>`);
  assert.ok(page.includes(`<main>\n${maps.join('\n')}\n</main>`));
  // MapLibre GL JS comes pinned by its hashes, and the script that draws the maps parses.
  const pinned = (file, tag) => new RegExp(`<${tag} [a-z]+="https://unpkg\\.com/maplibre-gl@5\\.24\\.2/dist/maplibre-gl\\.${file}" integrity="sha384-[A-Za-z0-9+/]{64}"`);
  assert.match(page, pinned('js', 'script'));
  assert.match(page, pinned('css', 'link rel="stylesheet"'));
  const [, script] = page.match(/<script>\n(.*?)<\/script>/s) ?? assert.fail('no script');
  assert.doesNotThrow(() => new Function(script));
  assert.match(script, /new maplibregl\.Map\(/);
});

test('the review page takes its own colours from the tokens of Givre clair', () => {
  const palette = palettes(readFileSync(new URL('../../design/dist/schuss-theme.css', import.meta.url), 'utf8'))['givre-light'];
  const [, sheet] = outputs()['review.html'].match(/<style>\n(.*?)<\/style>/s) ?? assert.fail('no style');
  assert.match(sheet, new RegExp(`^body \\{[^}]*color: ${palette.text};[^}]*background: ${palette.bg};`, 'm'));
  const written = sheet.match(/#[0-9a-fA-F]{3,8}\b/g);
  assert.ok(written.length >= 2);
  for (const colour of written) assert.ok(Object.values(palette).includes(colour), colour);
});

test('the review page keeps its data out of the markup', () => {
  const bundle = { resort: { bbox: [0, 0, 1, 1] }, attribution: '<b>' };
  const legends = { 'givre-light': [{ rating: '</script>' }] };
  const page = review({ 'givre-light': { name: '</script><script>alert(1)</script>' } }, {}, bundle, { bg: '#ffffff', text: '#000000' }, legends);
  const [, json] = page.match(/<script type="application\/json" id="data">(.*?)<\/script>/s);
  assert.deepEqual(JSON.parse(json), { styles: { 'givre-light': { name: '</script><script>alert(1)</script>' } }, features: {}, bbox: [0, 0, 1, 1], attribution: '<b>', legends });
  assert.doesNotMatch(json, /</);
});
