// The pictograms (marks.mjs): one per lift and place of the bundle contract, drawn in pictograms/,
// and one per difficulty level in light and dark; that none looks like another, at the sizes of
// the map; and the contrast of the run colours on the grounds where they are placed.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import { contrastRatio, luminance } from '../color.mjs';
import { resolve } from '../gate.mjs';
import { assets, pictograms, rasterize } from '../marks.mjs';
import { CONVENTIONS, DIFFICULTIES, LIFTS, LOOKS, PALETTES, PLACES, RUNS } from './expected.mjs';

const read = (name) => JSON.parse(readFileSync(new URL(`../${name}`, import.meta.url), 'utf8'));
const TOKENS = read('tokens.json');
const CHECKS = read('checks.json');
// WCAG 2.1, 1.4.11 Non-text Contrast: 3:1 for a graphic against what is next to it.
const GRAPHIC = CHECKS.levels.graphic;
const colour = (path) => resolve(TOKENS, `{color.${path}}`);
const SOURCES = new URL('../pictograms/', import.meta.url);
const DRAWN = readdirSync(SOURCES).sort();
const FILES = await assets();
const text = (name) => Buffer.from(FILES.get(name)).toString('utf8');
const run = (look, scheme) => text(`pictograms/run_${look}_${scheme}.svg`);
// The sizes the map draws a pictogram at: 24 px, and 16 px in a list or when zoomed out.
const SIZES = [24, 16];

// The shapes of an SVG in order, each with its attributes.
const shapes = (svg) =>
  [...svg.matchAll(/<(path|circle|rect|polygon)\b([^>]*?)\/>/g)].map(([, tag, body]) => ({
    tag,
    ...Object.fromEntries([...body.matchAll(/([a-z-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value])),
  }));

// The straight colours of an SVG drawn at `width` px, and the alpha of each pixel.
async function drawn(svg, width) {
  const { data } = await rasterize(svg, width);
  return { data, alpha: data.filter((_, at) => at % 4 === 3) };
}

// The ink of a picture: 1 where a pixel is more than half covered.
const ink = (alpha) => alpha.map((value) => (value > 127 ? 1 : 0));

// The share of two pictures that differs: of the pixels inked in either, those where `differ`
// holds.
function share(first, second, differ) {
  const union = [...first.keys()].filter((index) => first[index] || second[index]);
  return union.filter(differ).length / union.length;
}

// Every pair of a list, once.
const pairs = (list) => list.flatMap((first, index) => list.slice(index + 1).map((second) => [first, second]));

test('every lift and every place of the bundle contract has its pictogram, and only those', () => {
  const kinds = (prefix) => DRAWN.filter((name) => name.startsWith(prefix)).map((name) => name.slice(prefix.length, -'.svg'.length));
  assert.deepEqual(kinds('lift_'), [...LIFTS].sort());
  assert.deepEqual(kinds('place_'), [...PLACES].sort());
  assert.equal(DRAWN.length, LIFTS.length + PLACES.length);
  // dist/ gives each source as it is.
  for (const name of DRAWN) assert.ok(Buffer.from(FILES.get(`pictograms/${name}`)).equals(readFileSync(new URL(name, SOURCES))), name);
});

test('every difficulty of the bundle has a level in each convention, and each level its pictogram in light and dark', () => {
  // contracts/README.md, "La difficulté": a level for each value of difficulty in each convention
  // of the bundle; null has none, and no pictogram.
  assert.deepEqual(Object.keys(LOOKS).sort(), [...CONVENTIONS].sort());
  for (const convention of CONVENTIONS) assert.deepEqual(Object.keys(LOOKS[convention]).sort(), [...DIFFICULTIES].sort(), convention);
  assert.deepEqual([...new Set(CONVENTIONS.flatMap((convention) => Object.values(LOOKS[convention])))].sort(), [...RUNS].sort());
  const levels = [...FILES.keys()].filter((name) => name.startsWith('pictograms/run_'));
  assert.deepEqual(levels, RUNS.flatMap((look) => ['light', 'dark'].map((scheme) => `pictograms/run_${look}_${scheme}.svg`)));
});

test('the drawn pictograms come in name order, whatever order the file system lists them in, then the levels', () => {
  const names = (listed) => pictograms(listed).map(([name]) => name);
  const sorted = ['pictograms/lift_t_bar.svg', 'pictograms/place_bar.svg', 'pictograms/run_green_light.svg'];
  assert.deepEqual(names(['place_bar.svg', 'lift_t_bar.svg']).slice(0, 3), sorted);
  assert.deepEqual(names(['lift_t_bar.svg', 'place_bar.svg']).slice(0, 3), sorted);
  assert.equal(names([]).length, 2 * RUNS.length);
});

test('a lift or a place is drawn in currentColor alone, on a grid of 24, and stays inside it', async () => {
  const root =
    '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">\n';
  for (const name of DRAWN) {
    const svg = readFileSync(new URL(name, SOURCES), 'utf8');
    assert.ok(svg.startsWith(root) && svg.endsWith('</svg>\n'), name);
    // One colour, the app's: no other paint, no style, text, image or reference.
    assert.deepEqual([...svg.matchAll(/(?:fill|stroke)="([^"]*)"/g)].map(([, value]) => value).filter((value) => !['none', 'currentColor'].includes(value)), [], name);
    assert.doesNotMatch(svg, /style|class=|<text|<image|<use|href|transform|opacity|dasharray/, name);
  }
  // Drawn with 6 units of margin all around, the ink of every pictogram stays in the middle
  // 24 × 24, at 2 px a unit.
  for (const svg of [...DRAWN.map((name) => readFileSync(new URL(name, SOURCES), 'utf8')), ...RUNS.flatMap((look) => [run(look, 'light'), run(look, 'dark')])]) {
    const wide = svg.replace('viewBox="0 0 24 24"', 'viewBox="-6 -6 36 36"').replace('width="24" height="24"', 'width="36" height="36"');
    const { alpha } = await drawn(wide, 72);
    const outside = [...ink(alpha)].filter((on, index) => on && [index % 72, Math.floor(index / 72)].some((at) => at < 12 || at >= 60));
    assert.deepEqual([outside.length, alpha.some((value) => value > 127)], [0, true], svg);
  }
});

test('no two lifts or places look alike: a fifth of their ink differs at 24 and 16 px', async () => {
  for (const side of SIZES) {
    const inks = await Promise.all(DRAWN.map(async (name) => [name, ink((await drawn(readFileSync(new URL(name, SOURCES), 'utf8'), side)).alpha)]));
    for (const [[a, first], [b, second]] of pairs(inks)) {
      const found = share(first, second, (index) => first[index] !== second[index]);
      assert.ok(found >= 0.2, `${side} px: ${a} and ${b}: ${found.toFixed(3)}`);
    }
  }
});

test('the levels read without colour: a circle, a square, a triangle, a diamond, two, two with a bang, and a diamond with a track', () => {
  const tags = (look) => shapes(run(look, 'light')).map(({ tag }) => tag);
  assert.deepEqual(RUNS.map(tags), [['circle'], ['rect'], ['polygon'], ['polygon'], ['polygon', 'polygon'], ['polygon', 'polygon', 'rect', 'circle'], ['polygon', 'path']]);
  // A square has its sides equal, a triangle three corners, a diamond four, each on an axis of
  // its centre.
  const [square] = shapes(run('blue', 'light'));
  assert.equal(square.width, square.height);
  const corners = (shape) => shape.points.split(' ').map((point) => point.split(',').map(Number));
  assert.equal(corners(shapes(run('red', 'light'))[0]).length, 3);
  for (const look of ['black', 'double_black', 'extreme', 'freeride']) {
    for (const shape of shapes(run(look, 'light')).filter(({ tag }) => tag === 'polygon')) {
      const [[topX, top], [right, rightY], [bottomX, bottom], [left, leftY]] = corners(shape);
      assert.deepEqual([topX, rightY, bottomX, leftY.toFixed(2)], [bottomX, leftY, topX, rightY.toFixed(2)], look);
      assert.equal((right - left).toFixed(2), (bottom - top).toFixed(2), look);
    }
  }
  // A level is its shapes and nothing else, in light and in dark.
  const root = '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">\n</svg>\n';
  for (const look of RUNS) for (const scheme of ['light', 'dark']) assert.equal(run(look, scheme).replace(/<(?:circle|rect|polygon|path)\b[^>]*\/>\n/g, ''), root, `${look} ${scheme}`);
});

test('in dark, a level keeps the silhouette of light: the casing of a black run is inside its edge', async () => {
  for (const look of RUNS) {
    for (const side of [48, ...SIZES]) {
      const [light, dark] = await Promise.all(['light', 'dark'].map(async (scheme) => (await drawn(run(look, scheme), side)).alpha));
      assert.ok(Buffer.from(light).equals(Buffer.from(dark)), `${look} at ${side} px`);
    }
  }
});

test('each level takes the run colours of its scheme; in dark, a black run has its casing, 2 units wide', () => {
  for (const scheme of ['light', 'dark']) {
    const own = (name) => colour(`run.${scheme}.${name}`);
    const paints = (look) => shapes(run(look, scheme)).map((shape) => [shape.fill, shape.stroke]);
    for (const look of ['green', 'blue', 'red']) assert.deepEqual(paints(look), [[own(look), undefined]], `${look} ${scheme}`);
    // In light, the black is alone; in dark, the casing of the map is the shape and the black
    // fills it 2 units in: a corner of a diamond moves in by 2√2.
    const black = scheme === 'dark' ? [[own('casingBlack'), undefined], [own('black'), undefined]] : [[own('black'), undefined]];
    assert.deepEqual(paints('black'), black, `black ${scheme}`);
    assert.deepEqual(paints('double_black'), [...black, ...black], `double black ${scheme}`);
    // The bang of the extreme is in the black of light, and in the casing in dark.
    const bang = scheme === 'dark' ? own('casingBlack') : own('black');
    assert.deepEqual(paints('extreme'), [...black, ...black, [bang, undefined], [bang, undefined]], `extreme ${scheme}`);
    const top = (shape) => Number(shape.points.split(' ')[0].split(',')[1]);
    for (const look of scheme === 'dark' ? ['black', 'double_black', 'extreme'] : []) {
      const diamonds = shapes(run(look, scheme)).filter(({ tag }) => tag === 'polygon');
      for (let index = 0; index < diamonds.length; index += 2) assert.equal((top(diamonds[index + 1]) - top(diamonds[index])).toFixed(2), (2 * Math.SQRT2).toFixed(2), look);
    }
    // The freeride: its yellow, with an outline and a track in the black of the scheme, 2 units
    // wide, the outline joined round and the track ended round, as on the sheet.
    assert.deepEqual(paints('freeride'), [[own('freeride'), own('black')], ['none', own('black')]], `freeride ${scheme}`);
    const strokes = shapes(run('freeride', scheme)).map((shape) => [shape['stroke-width'], shape['stroke-linejoin'], shape['stroke-linecap']]);
    assert.deepEqual(strokes, [['2', 'round', undefined], ['2', undefined, 'round']], `freeride ${scheme}`);
  }
});

// What each level shows against its ground, and what it shows inside that. In dark, a black run
// shows its casing against the ground; the outline of the freeride melts into a dark ground
// (1.0:1), so there its yellow draws the edge.
const EDGES = {
  light: { green: ['green'], blue: ['blue'], red: ['red'], black: ['black'], double_black: ['black'], extreme: ['black'], freeride: ['black'] },
  dark: { green: ['green'], blue: ['blue'], red: ['red'], black: ['casingBlack'], double_black: ['casingBlack'], extreme: ['casingBlack'], freeride: ['freeride'] },
};
const INSIDE = {
  light: { freeride: [['freeride', 'black']] },
  dark: { black: [['black', 'casingBlack']], double_black: [['black', 'casingBlack']], extreme: [['black', 'casingBlack']], freeride: [['freeride', 'black']] },
};

test('every level contrasts with the grounds it is placed on, in the four palettes, and the gate checks each pair', () => {
  // The pairs of checks.json at the level of a graphic or above, in colours, for a palette.
  const gated = (theme, scheme) =>
    new Set(
      CHECKS.contrast
        .filter(({ level, schemes }) => CHECKS.levels[level] >= GRAPHIC && (schemes === undefined || schemes.includes(scheme)))
        .map(({ fg, bg }) => [fg, bg].map((ref) => resolve(TOKENS, ref.replaceAll('$theme', theme).replaceAll('$scheme', scheme))).join(' / ')),
    );
  for (const [theme, scheme] of PALETTES) {
    const checked = gated(theme, scheme);
    const own = (name) => colour(`run.${scheme}.${name}`);
    // The legend, the run card and the lists show a level on the background and on a card; the
    // map, with the option of decision 0018, on its base.
    const grounds = ['bg', 'card', 'mapBase'].map((role) => colour(`${theme}.${scheme}.${role}`));
    const found = [
      ...RUNS.flatMap((look) => EDGES[scheme][look].flatMap((edge) => grounds.map((ground) => [own(edge), ground]))),
      ...RUNS.flatMap((look) => (INSIDE[scheme][look] ?? []).map(([inner, outer]) => [own(inner), own(outer)])),
    ];
    for (const [fg, bg] of found) {
      const ratio = contrastRatio(fg, bg);
      assert.ok(ratio >= GRAPHIC, `${theme} ${scheme}: ${fg} on ${bg}: ${ratio.toFixed(2)}:1`);
      assert.ok(checked.has(`${fg} / ${bg}`), `${theme} ${scheme}: ${fg} on ${bg} is not in checks.json`);
    }
  }
});

test('no two levels have the same silhouette: a tenth of it differs, at 24 and 16 px', async () => {
  for (const side of SIZES) {
    // Without colour: a tenth of the silhouettes differs, the threshold of the board's shapes,
    // whose closest pair, the circle and the square, differ by 16 % (caps of 4 × 0.054 h² and
    // corners of 0.168 h², for a union of 2.384 h²).
    const silhouettes = await Promise.all(RUNS.map(async (look) => [look, ink((await drawn(run(look, 'light'), side)).alpha)]));
    for (const [[a, first], [b, second]] of pairs(silhouettes)) {
      const found = share(first, second, (index) => first[index] !== second[index]);
      assert.ok(found >= 0.1, `${side} px: ${a} and ${b}: ${found.toFixed(3)}`);
    }
  }
});

test('no two levels look alike in grey on the map base: a fifth of their pixels differ in luminance, at 24 and 16 px', async () => {
  for (const side of SIZES) {
    // On the map base of each palette, a pixel differs when its relative luminance differs by a
    // tenth (WCAG 2). This is what tells the freeride from the black diamond, and the green circle
    // from the blue square, whose colours are as light as each other: the circle, 17.2 across in a
    // square of 18, leaves 1 - π × 8.6² / (18² - (4 - π) × 1²) = 28 % of the square outside it.
    for (const [theme, scheme] of PALETTES) {
      const base = colour(`${theme}.${scheme}.mapBase`);
      const ground = [1, 3, 5].map((at) => parseInt(base.slice(at, at + 2), 16));
      const greys = await Promise.all(
        RUNS.map(async (look) => {
          const { data, alpha } = await drawn(run(look, scheme), side);
          const grey = new Float64Array(alpha.length);
          for (let index = 0; index < alpha.length; index += 1) {
            const mixed = ground.map((under, channel) => Math.round((data[index * 4 + channel] * alpha[index] + under * (255 - alpha[index])) / 255));
            grey[index] = luminance(`#${mixed.map((value) => value.toString(16).padStart(2, '0')).join('')}`);
          }
          return [look, ink(alpha), grey];
        }),
      );
      for (const [[a, first, one], [b, second, other]] of pairs(greys)) {
        const found = share(first, second, (index) => Math.abs(one[index] - other[index]) >= 0.1);
        assert.ok(found >= 0.2, `${side} px, ${theme} ${scheme}: ${a} and ${b}: ${found.toFixed(3)}`);
      }
    }
  }
});
