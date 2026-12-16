// The map style (style.mjs) in its four palettes: valid for MapLibre, coloured with the tokens of
// design/dist/ only, a run coloured and marked by its difficulty in the convention of its resort,
// anything else neutral, and readable on the background of the map.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { Color, createPropertyExpression, featureFilter, latest, validateStyleMin } from '@maplibre/maplibre-gl-style-spec';

import { contrastRatio } from '../../design/color.mjs';
import { palettes, style } from '../style.mjs';

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const PALETTES = palettes(read('../../design/dist/schuss-theme.css'));
const STYLES = ['givre-light', 'givre-dark', 'poudreuse-light', 'poudreuse-dark'].map((name) => {
  const [theme, scheme] = name.split('-');
  return { name, palette: PALETTES[name], style: style(theme, scheme, PALETTES[name]) };
});
const SCHEMA = JSON.parse(read('../../contracts/bundle.schema.json')).$defs;
const CONVENTIONS = SCHEMA.resort.properties.difficulty_convention.enum;
const DIFFICULTIES = SCHEMA.run.properties.difficulty.enum;

// Decision 0016, after decision 0005: the European green, blue, red and black; the green circle,
// blue square, black diamond and double black diamond of North America; Japan's green, red and
// black. The pictogram goes with the colour: round, square, triangle, diamond (docs/identite.md).
const GREEN = ['runGreen', 'runCasing', 'difficulty-circle'];
const BLUE = ['runBlue', 'runCasing', 'difficulty-square'];
const RED = ['runRed', 'runCasing', 'difficulty-triangle'];
const BLACK = ['runBlack', 'runCasingBlack', 'difficulty-diamond'];
const DOUBLE_BLACK = ['runBlack', 'runCasingBlack', 'difficulty-double-diamond'];
const RATED = {
  europe: { novice: GREEN, easy: BLUE, intermediate: RED, advanced: BLACK },
  north_america: { novice: GREEN, easy: GREEN, intermediate: BLUE, advanced: BLACK, expert: DOUBLE_BLACK },
  japan: { novice: GREEN, easy: GREEN, intermediate: RED, advanced: BLACK },
};
const UNRATED = [
  ...CONVENTIONS.flatMap((convention) =>
    DIFFICULTIES.filter((difficulty) => !Object.hasOwn(RATED[convention], difficulty)).map((difficulty) => ({ convention, difficulty })),
  ),
  { convention: 'europe' },
  { convention: 'europe', difficulty: 'Easy' },
  { convention: 'europe', difficulty: 1 },
  { difficulty: 'easy' },
  { convention: null, difficulty: 'easy' },
  { convention: 'mars', difficulty: 'easy' },
];
const RUN_COLOURS = ['runGreen', 'runBlue', 'runRed', 'runBlack'];

const layer = (s, id) => s.layers.find((found) => found.id === id) ?? assert.fail(`no layer ${id}`);
const hex = (colour) => `#${[colour.r, colour.g, colour.b].map((c) => Math.round(c * 255).toString(16).padStart(2, '0')).join('')}`;
const place = (l, key) => (Object.hasOwn(l.paint ?? {}, key) ? 'paint' : 'layout');
// The keys of the colours that `l` paints.
const colourKeys = (l) => Object.keys(l.paint ?? {}).filter((key) => latest[`paint_${l.type}`][key].type === 'color');

// What MapLibre gives for property `key` of layer `l`, at zoom 15, for a feature with `properties`:
// a colour as #rrggbb, an image by its name.
function value(l, key, properties = {}) {
  const where = place(l, key);
  const parsed = createPropertyExpression(l[where][key], `${l.id}.${key}`, latest[`${where}_${l.type}`][key]);
  assert.equal(parsed.result, 'success', `${l.id}.${key}`);
  const result = parsed.value.evaluate({ zoom: 15 }, { type: 2, properties });
  return result instanceof Color ? hex(result) : (result?.name ?? result);
}
const passes = (l, properties) => l.filter === undefined || featureFilter(l.filter, `${l.id}.filter`).filter({ zoom: 15 }, { type: 2, properties });

// Every string of `node` that MapLibre reads as a colour.
const colours = (node) =>
  typeof node === 'string' ? (Color.parse(node) === undefined ? [] : [node]) : typeof node === 'object' && node !== null ? Object.values(node).flatMap(colours) : [];

test('palettes reads the four palettes of design/dist/schuss-theme.css', () => {
  // Values of design/dist/schuss-theme.css: the font of the first :root rule reaches every palette.
  assert.deepEqual(Object.keys(PALETTES).sort(), ['givre-dark', 'givre-light', 'poudreuse-dark', 'poudreuse-light']);
  assert.equal(PALETTES['givre-light'].mapBase, '#e4eaee');
  assert.equal(PALETTES['givre-dark'].runCasingBlack, '#848b94');
  assert.equal(PALETTES['poudreuse-light'].contourIdx, '#8f8aa6');
  assert.equal(PALETTES['poudreuse-dark'].mapBase, '#0b0a10');
  assert.equal(PALETTES['poudreuse-dark'].fontText, 'Archivo');
  assert.throws(() => palettes(':root {\n  --schuss-bg: #000000;\n}\n\n:root[data-theme="heure-rose"] {\n  --schuss-bg: #000000;\n}\n'), /heure-rose/);
  assert.throws(() => style('givre', 'light', { ...PALETTES['givre-light'], mapBase: undefined }), /mapBase/);
});

test('each style is valid for the style spec of MapLibre', () => {
  for (const { name, style: s } of STYLES) {
    assert.deepEqual(validateStyleMin(s).map(String), [], name);
    assert.equal(s.version, 8, name);
    assert.deepEqual(s.metadata, { 'schuss:theme': name.split('-')[0], 'schuss:scheme': name.split('-')[1] });
  }
  assert.notDeepEqual(validateStyleMin({ ...STYLES[0].style, glyphs: 'glyphs' }), []);
});

test('a style draws the features of the resort on its background, with empty slots for the relief and the basemap', () => {
  const empty = { type: 'geojson', data: { type: 'FeatureCollection', features: [] } };
  for (const { name, palette, style: s } of STYLES) {
    assert.deepEqual(s.sources, { runs: empty, lifts: empty, stations: empty, pois: empty }, name);
    assert.deepEqual(
      s.layers.map((l) => l.id),
      ['background', 'slot-relief', 'slot-basemap', 'run-casings', 'runs', 'runs-unrated', 'lifts', 'stations', 'pois', 'run-pictograms', 'run-labels', 'lift-labels', 'poi-labels'],
    );
    assert.equal(layer(s, 'background').paint['background-color'], palette.mapBase, name);
    for (const slot of ['slot-relief', 'slot-basemap']) assert.deepEqual(layer(s, slot), { id: slot, type: 'background', layout: { visibility: 'none' } });
    // Names along the lines, the pictogram upright.
    for (const id of ['run-labels', 'lift-labels', 'run-pictograms']) assert.equal(layer(s, id).layout['symbol-placement'], 'line', id);
    assert.equal(layer(s, 'run-pictograms').layout['icon-rotation-alignment'], 'viewport');
    assert.equal(value(layer(s, 'run-labels'), 'text-field', { name: 'La Combe', ref: '7' }).toString(), 'La Combe');
    assert.equal(value(layer(s, 'run-labels'), 'text-field', { name: null, ref: '7' }).toString(), '7');
    assert.equal(value(layer(s, 'poi-labels'), 'icon-image', { kind: 'first_aid' }), 'poi-first_aid');
    assert.deepEqual(layer(s, 'run-labels').layout['text-font'], [`${palette.fontText} SemiBold`]);
  }
});

test('every colour of a style is a colour of its palette in design/dist', () => {
  for (const { name, palette, style: s } of STYLES) {
    const found = colours(s);
    assert.ok(found.length >= 10, name);
    for (const colour of found) assert.ok(Object.values(palette).includes(colour), `${name}: ${colour} is no token of the palette`);
  }
});

test('a run takes the colour, the casing and the pictogram of its difficulty in the convention of its resort', () => {
  for (const { name, palette, style: s } of STYLES) {
    for (const convention of CONVENTIONS) {
      for (const [difficulty, [colour, casing, pictogram]] of Object.entries(RATED[convention])) {
        const run = { convention, difficulty, name: 'La Combe' };
        const at = `${name}, ${convention}, ${difficulty}`;
        assert.deepEqual(['runs', 'runs-unrated', 'run-pictograms'].map((id) => passes(layer(s, id), run)), [true, false, true], at);
        assert.equal(value(layer(s, 'runs'), 'line-color', run), palette[colour], at);
        assert.equal(value(layer(s, 'run-casings'), 'line-color', run), palette[casing], at);
        assert.equal(value(layer(s, 'run-pictograms'), 'icon-image', run), pictogram, at);
        assert.equal(value(layer(s, 'run-pictograms'), 'icon-color', run), palette[colour], at);
        assert.equal(value(layer(s, 'run-pictograms'), 'icon-halo-color', run), palette[casing], at);
      }
    }
  }
});

// The choice of the user, on 16 December 2026: in the dark, the pictogram of a black run stays
// black, outlined with 2 px of the casing of the black run (#848B94 in design/dist/).
test('in the dark palettes, the pictogram of a black run stays black, outlined with 2 px of its casing', () => {
  for (const { name, palette, style: s } of STYLES.filter((found) => found.name.endsWith('-dark'))) {
    const background = layer(s, 'background').paint['background-color'];
    assert.equal(palette.runCasingBlack, '#848b94', name);
    assert.ok(contrastRatio(palette.runCasingBlack, background) >= 3, name);
    for (const convention of CONVENTIONS) {
      for (const [difficulty, [colour]] of Object.entries(RATED[convention])) {
        const run = { convention, difficulty };
        const at = `${name}, ${convention}, ${difficulty}`;
        const black = colour === 'runBlack';
        assert.equal(value(layer(s, 'run-pictograms'), 'icon-halo-width', run), black ? 2 : 1, at);
        if (black) {
          assert.equal(value(layer(s, 'run-pictograms'), 'icon-color', run), palette.runBlack, at);
          assert.equal(value(layer(s, 'run-pictograms'), 'icon-halo-color', run), palette.runCasingBlack, at);
        }
      }
    }
  }
});

test('in the light palettes, every pictogram keeps its outline of 1 px', () => {
  const light = STYLES.filter((found) => found.name.endsWith('-light'));
  assert.equal(light.length, 2);
  for (const { name, style: s } of light) assert.equal(layer(s, 'run-pictograms').paint['icon-halo-width'], 1, name);
});

test('a run of no difficulty known in its convention is neutral, never in the colour of a run', () => {
  for (const { name, palette, style: s } of STYLES) {
    const reserved = RUN_COLOURS.map((key) => palette[key]);
    for (const run of UNRATED) {
      const at = `${name}, ${JSON.stringify(run)}`;
      assert.deepEqual(['runs', 'runs-unrated', 'run-pictograms'].map((id) => passes(layer(s, id), run)), [false, true, false], at);
      for (const l of s.layers.filter((found) => found.source === 'runs' && passes(found, run))) {
        for (const key of colourKeys(l)) assert.ok(!reserved.includes(value(l, key, run)), `${at}: ${l.id} ${key}`);
      }
      // Past their filters too, the layers of rated runs give it no colour of a run.
      assert.equal(value(layer(s, 'runs'), 'line-color', run), palette.text2, at);
      assert.equal(value(layer(s, 'run-pictograms'), 'icon-color', run), palette.text2, at);
      assert.equal(value(layer(s, 'run-pictograms'), 'icon-image', run), null, at);
    }
    assert.equal(layer(s, 'runs-unrated').paint['line-color'], palette.text2, name);
  }
});

test('the difficulty reads without colour: one pictogram for each colour of a run, a dashed line without one', () => {
  for (const { name, palette, style: s } of STYLES) {
    const pictograms = new Map();
    for (const convention of [...CONVENTIONS, 'mars']) {
      for (const difficulty of DIFFICULTIES) {
        const run = { convention, difficulty };
        const colour = value(layer(s, 'runs'), 'line-color', run);
        const pictogram = passes(layer(s, 'run-pictograms'), run) ? value(layer(s, 'run-pictograms'), 'icon-image', run) : null;
        assert.equal(pictogram !== null, RUN_COLOURS.some((key) => palette[key] === colour), `${name}, ${convention}, ${difficulty}`);
        if (pictogram !== null) pictograms.set(pictogram, [...(pictograms.get(pictogram) ?? []), colour]);
      }
    }
    // A pictogram has one colour, and no two colours share one: green, blue, red, black, and
    // the double black of North America.
    assert.equal(pictograms.size, 5, name);
    for (const [pictogram, seen] of pictograms) assert.equal(new Set(seen).size, 1, `${name}: ${pictogram}`);
    assert.equal(new Set([...pictograms.values()].map(([colour]) => colour)).size, 4, name);
    assert.equal(layer(s, 'runs').paint['line-dasharray'], undefined, name);
    assert.ok(layer(s, 'runs-unrated').paint['line-dasharray'].length >= 2, name);
  }
});

test('the names of the map pass AAA on its background and on their halo, in the four palettes', () => {
  for (const { name, style: s } of STYLES) {
    const background = layer(s, 'background').paint['background-color'];
    const labelled = s.layers.filter((l) => l.layout?.['text-field'] !== undefined);
    assert.deepEqual(labelled.map((l) => l.id), ['run-labels', 'lift-labels', 'poi-labels'], name);
    for (const l of labelled) {
      const text = value(l, 'text-color');
      assert.ok(contrastRatio(text, background) >= 7, `${name}: ${l.id} on the background`);
      assert.ok(contrastRatio(text, value(l, 'text-halo-color')) >= 7, `${name}: ${l.id} on its halo`);
    }
  }
});

test('runs, lifts and stations stand out from the background, in the four palettes', () => {
  // WCAG 2.2, 1.4.11: 3 for a graphic. A run that does not reach it on its own does on its
  // casing, which reaches it on the background.
  const graphic = (a, b) => contrastRatio(a, b) >= 3;
  for (const { name, style: s } of STYLES) {
    const background = layer(s, 'background').paint['background-color'];
    for (const run of [...CONVENTIONS.flatMap((convention) => DIFFICULTIES.map((difficulty) => ({ convention, difficulty }))), ...UNRATED]) {
      const id = passes(layer(s, 'runs'), run) ? 'runs' : 'runs-unrated';
      const [colour, casing] = [value(layer(s, id), 'line-color', run), value(layer(s, 'run-casings'), 'line-color', run)];
      assert.ok(graphic(colour, background) || (graphic(casing, background) && graphic(colour, casing)), `${name}: ${JSON.stringify(run)}`);
    }
    assert.ok(graphic(value(layer(s, 'lifts'), 'line-color'), background), `${name}: lifts`);
    assert.ok(graphic(value(layer(s, 'stations'), 'circle-color'), background), `${name}: stations`);
    assert.ok(graphic(value(layer(s, 'pois'), 'circle-stroke-color'), background), `${name}: places`);
  }
});
