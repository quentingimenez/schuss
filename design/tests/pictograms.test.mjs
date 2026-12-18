// The pictograms (marks.mjs): one per lift and place of the bundle contract, drawn in pictograms/,
// and one per difficulty level in light and dark; that no lift or place looks like another, at the
// sizes of the map; that each level is drawn as on the board the user chose; and the contrast of
// the run colours on the grounds where they are placed.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import { contrastRatio } from '../color.mjs';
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
// The levels as the board of 17 December 2026 draws them, the board the user chose them on: its
// drafts copied byte for byte, the extreme and the freeride in their variant A.
const BOARD = new URL('board/', import.meta.url);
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

// An SVG on a grid of 24, drawn with 6 units of margin all around.
const widen = (svg) => svg.replace('viewBox="0 0 24 24"', 'viewBox="-6 -6 36 36"').replace('width="24" height="24"', 'width="36" height="36"');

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

test('a lift or a place is drawn in currentColor alone, on a grid of 24, with known shapes and attributes only', () => {
  const root =
    '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">\n';
  // The shapes and their geometry, then the paint: the app's colour or none. Any other attribute,
  // a colour, a style, a transform, an opacity or a dash, and any other element, a text, an image
  // or a reference, is refused.
  const GEOMETRY = { path: ['d'], circle: ['cx', 'cy', 'r'], ellipse: ['cx', 'cy', 'rx', 'ry'] };
  const PAINT = { fill: ['none', 'currentColor'], stroke: ['none', 'currentColor'], 'fill-rule': ['evenodd'] };
  for (const name of DRAWN) {
    const svg = readFileSync(new URL(name, SOURCES), 'utf8');
    assert.ok(svg.startsWith(root) && svg.endsWith('</svg>\n'), name);
    const body = svg.slice(root.length, -'</svg>\n'.length);
    assert.ok(body.length > 0 && body.endsWith('\n'), name);
    for (const line of body.slice(0, -1).split('\n')) {
      const element = /^<([a-z]+)((?: [a-z-]+="[^"]*")+)\/>$/.exec(line);
      assert.ok(element !== null && Object.hasOwn(GEOMETRY, element[1]), `${name}: ${line}`);
      for (const [, attribute, value] of element[2].matchAll(/ ([a-z-]+)="([^"]*)"/g)) {
        const known = GEOMETRY[element[1]].includes(attribute) || (Object.hasOwn(PAINT, attribute) && PAINT[attribute].includes(value));
        assert.ok(known, `${name}: ${attribute}="${value}"`);
      }
    }
  }
});

test('every pictogram stays inside its grid of 24, but for the casing of the dark extreme, as on the board', async () => {
  // Drawn with 6 units of margin all around, at 10 px a unit, no pixel outside the middle 24 × 24
  // holds any ink at all.
  const scale = 10;
  const side = 36 * scale;
  const outside = [];
  const files = [
    ...DRAWN.map((name) => [name, readFileSync(new URL(name, SOURCES), 'utf8')]),
    ...RUNS.flatMap((look) => ['light', 'dark'].map((scheme) => [`run_${look}_${scheme}.svg`, run(look, scheme)])),
  ];
  for (const [name, svg] of files) {
    const { alpha } = await drawn(widen(svg), side);
    assert.ok(alpha.some((value) => value > 127), name);
    const past = alpha.some((value, index) => value > 0 && [index % side, Math.floor(index / side)].some((at) => at < 6 * scale || at >= 30 * scale));
    if (past) outside.push(name);
  }
  // The board draws the diamonds of the extreme out to 0.6 and 23.4; in dark, the round join of
  // their casing, a stroke of 2.06 on the edge, reaches 1.03 further, 0.43 past the left and the
  // right of the grid. The grid clips it, on the board as in dist/ (the board test below).
  assert.deepEqual(outside, ['run_extreme_dark.svg']);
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

test('each level is drawn as on the board the user chose, pixel for pixel, at 48, 24 and 16 px and past its grid', async () => {
  // The board is the drawing the user chose the levels on (decision 0018): dist/ draws them as
  // it does, in colour, at the sizes of the map and of the board, and with a margin all around.
  assert.deepEqual(readdirSync(BOARD).sort(), RUNS.flatMap((look) => ['light', 'dark'].map((scheme) => `run_${look}_${scheme}.svg`)).sort());
  for (const look of RUNS) {
    for (const scheme of ['light', 'dark']) {
      const board = readFileSync(new URL(`run_${look}_${scheme}.svg`, BOARD), 'utf8');
      for (const [view, side] of [[(svg) => svg, 48], [(svg) => svg, 24], [(svg) => svg, 16], [widen, 360]]) {
        const [theirs, ours] = await Promise.all([board, run(look, scheme)].map(async (svg) => (await drawn(view(svg), side)).data));
        assert.ok(Buffer.from(theirs).equals(Buffer.from(ours)), `${look} ${scheme} at ${side} px`);
      }
    }
  }
});

test('each level takes the run colours of its scheme; in dark, a black shape has the casing on its edge', () => {
  for (const scheme of ['light', 'dark']) {
    const own = (name) => colour(`run.${scheme}.${name}`);
    const paints = (look) => shapes(run(look, scheme)).map((shape) => [shape.fill, shape.stroke]);
    for (const look of ['green', 'blue', 'red']) assert.deepEqual(paints(look), [[own(look), undefined]], `${look} ${scheme}`);
    // In light, the black is alone; in dark, each black shape, the bang of the extreme too, is
    // filled in the black and takes the casing of the map as its stroke, on its edge and joined
    // round, as on the board.
    const black = scheme === 'dark' ? [own('black'), own('casingBlack')] : [own('black'), undefined];
    assert.deepEqual(paints('black'), [black], `black ${scheme}`);
    assert.deepEqual(paints('double_black'), [black, black], `double black ${scheme}`);
    assert.deepEqual(paints('extreme'), [black, black, black, black], `extreme ${scheme}`);
    const casing = scheme === 'dark' ? ['2.06', 'round'] : [undefined, undefined];
    for (const look of ['black', 'double_black', 'extreme']) {
      for (const shape of shapes(run(look, scheme))) assert.deepEqual([shape['stroke-width'], shape['stroke-linejoin']], casing, `${look} ${scheme}`);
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
