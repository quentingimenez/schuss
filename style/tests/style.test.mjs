// The map style (style.mjs) in its four palettes: valid for MapLibre, coloured with the tokens of
// design/dist/ only, a run coloured by its difficulty in the convention of its resort, its
// pictogram in the legend and in a hidden layer that an option of the apps shows, a known hard
// difficulty never like an unknown one, anything else neutral, lifts thin and never in the colour
// of a run, and the whole readable on the background of the map.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import { Color, createPropertyExpression, featureFilter, latest, validateStyleMin } from '@maplibre/maplibre-gl-style-spec';

import { contrastRatio } from '../../design/color.mjs';
import { features } from '../features.mjs';
import { legend, palettes, style } from '../style.mjs';

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const PALETTES = palettes(read('../../design/dist/schuss-theme.css'));
const STYLES = ['givre-light', 'givre-dark', 'poudreuse-light', 'poudreuse-dark'].map((name) => {
  const [theme, scheme] = name.split('-');
  return { name, palette: PALETTES[name], style: style(theme, scheme, PALETTES[name]) };
});
const BUNDLE = JSON.parse(read('../../fixtures/pralouvet-1850/bundle.json'));
const SCHEMA = JSON.parse(read('../../contracts/bundle.schema.json')).$defs;
const CONVENTIONS = SCHEMA.resort.properties.difficulty_convention.enum;
const DIFFICULTIES = SCHEMA.run.properties.difficulty.enum;
const KINDS = SCHEMA.run.properties.kind.enum;
// The kinds of runs drawn now, in the alpine style. The others (nordic, ski touring, sledging,
// walking, play areas, snow parks) wait for J4 (docs/cadrage.md): a snow park in the colour of its
// difficulty would read as a run.
const ALPINE = ['downhill', 'connection'];

// Decision 0016, after decision 0005 and the levels of contracts/README.md: the European green,
// blue, red and black; the green, blue, black and double black of North America; Japan's green,
// red and black. Each level has its pictogram, a drawing of design/dist/pictograms named without
// its scheme (decision 0018).
const GREEN = ['runGreen', 'runCasing', 'run_green'];
const BLUE = ['runBlue', 'runCasing', 'run_blue'];
const RED = ['runRed', 'runCasing', 'run_red'];
const BLACK = ['runBlack', 'runCasingBlack', 'run_black'];
const DOUBLE_BLACK = ['runBlack', 'runCasingBlack', 'run_double_black'];
// A known hard difficulty never looks like an unknown one: expert is a double black everywhere,
// extreme black and dashed, freeride yellow and dashed, cased in ink as its pictogram is (decision
// 0019), each with a pictogram of its own.
const HARD = {
  expert: DOUBLE_BLACK,
  freeride: ['runFreeride', 'runBlack', 'run_freeride'],
  extreme: ['runBlack', 'runCasingBlack', 'run_extreme'],
};
const RATED = {
  europe: { novice: GREEN, easy: BLUE, intermediate: RED, advanced: BLACK, ...HARD },
  north_america: { novice: GREEN, easy: GREEN, intermediate: BLUE, advanced: BLACK, ...HARD },
  japan: { novice: GREEN, easy: GREEN, intermediate: RED, advanced: BLACK, ...HARD },
};
const DASHED = ['run_freeride', 'run_extreme'];
// A downhill run with `properties`.
const downhill = (properties) => ({ kind: 'downhill', ...properties });
const ALL_RATED = CONVENTIONS.flatMap((convention) => Object.keys(RATED[convention]).map((difficulty) => downhill({ convention, difficulty })));
const UNRATED = [
  ...CONVENTIONS.flatMap((convention) =>
    DIFFICULTIES.filter((difficulty) => !Object.hasOwn(RATED[convention], difficulty)).map((difficulty) => downhill({ convention, difficulty })),
  ),
  downhill({ convention: 'europe' }),
  downhill({ convention: 'europe', difficulty: 'Easy' }),
  downhill({ convention: 'europe', difficulty: 1 }),
  downhill({ difficulty: 'easy' }),
  downhill({ convention: null, difficulty: 'easy' }),
  downhill({ convention: 'mars', difficulty: 'easy' }),
];
const RUN_COLOURS = ['runGreen', 'runBlue', 'runRed', 'runBlack', 'runFreeride'];
// The layers that draw the line of a run, one for each run.
const RUN_LINES = ['runs', 'runs-dashed', 'runs-unrated'];
const LINES = ['run-casings', ...RUN_LINES, 'lifts'];
const LABELLED = ['run-labels', 'lift-labels', 'poi-labels'];
const ZOOMS = Array.from({ length: 49 }, (_, index) => index / 2);

const layer = (s, id) => s.layers.find((found) => found.id === id) ?? assert.fail(`no layer ${id}`);
const hex = (colour) => `#${[colour.r, colour.g, colour.b].map((c) => Math.round(c * 255).toString(16).padStart(2, '0')).join('')}`;
const place = (l, key) => (Object.hasOwn(l.paint ?? {}, key) ? 'paint' : 'layout');
// The keys of the colours that `l` paints.
const colourKeys = (l) => Object.keys(l.paint ?? {}).filter((key) => latest[`paint_${l.type}`][key].type === 'color');

// What MapLibre gives for property `key` of layer `l`, at `zoom`, for a feature with `properties`:
// a colour as #rrggbb, an image by its name.
function value(l, key, properties = {}, zoom = 15) {
  const where = place(l, key);
  const parsed = createPropertyExpression(l[where][key], `${l.id}.${key}`, latest[`${where}_${l.type}`][key]);
  assert.equal(parsed.result, 'success', `${l.id}.${key}`);
  const result = parsed.value.evaluate({ zoom }, { type: 2, properties });
  return result instanceof Color ? hex(result) : (result?.name ?? result);
}
const passes = (l, properties) => l.filter === undefined || featureFilter(l.filter, `${l.id}.filter`).filter({ zoom: 15 }, { type: 2, properties });
// The layers of a style that draw a run, and the one that draws its line.
const drawing = (s, run) => s.layers.filter((l) => l.source === 'runs' && passes(l, run)).map((l) => l.id);
const line = (s, run) => {
  const found = RUN_LINES.filter((id) => passes(layer(s, id), run));
  assert.equal(found.length, 1, JSON.stringify(run));
  return layer(s, found[0]);
};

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
  // A token missing from a palette stops the build, which names the palette and the token.
  assert.throws(() => style('givre', 'light', { ...PALETTES['givre-light'], mapBase: undefined }), { message: 'givre light: no token mapBase in design/dist' });
  assert.throws(() => legend('dark', { ...PALETTES['poudreuse-dark'], text2: undefined }, 'europe'), { message: 'dark legend: no token text2 in design/dist' });
});

test('each style is valid for the style spec of MapLibre', () => {
  for (const { name, style: s } of STYLES) {
    assert.deepEqual(validateStyleMin(s).map(String), [], name);
    assert.equal(s.version, 8, name);
    assert.equal(s.name, `Schuss ${name.replace('-', ' ')}`);
    assert.deepEqual(s.metadata, { 'schuss:theme': name.split('-')[0], 'schuss:scheme': name.split('-')[1] });
  }
  assert.notDeepEqual(validateStyleMin({ ...STYLES[0].style, glyphs: 'glyphs' }), []);
});

test('a style draws the features of the resort on its background, with empty slots for the relief and the basemap', () => {
  const empty = { type: 'geojson', data: { type: 'FeatureCollection', features: [] } };
  for (const { name, palette, style: s } of STYLES) {
    const sources = Object.fromEntries(Object.entries(s.sources).map(([source, { attribution, ...rest }]) => [source, rest]));
    assert.deepEqual(sources, { runs: empty, lifts: empty, stations: empty, pois: empty }, name);
    assert.deepEqual(s.layers.map((l) => l.id), [
      'background',
      'slot-relief',
      'slot-basemap',
      'run-casings',
      'runs',
      'runs-dashed',
      'runs-unrated',
      'lifts',
      'stations',
      'pois',
      'runs-difficulty',
      'run-labels',
      'lift-labels',
      'poi-labels',
    ]);
    assert.equal(layer(s, 'background').paint['background-color'], palette.mapBase, name);
    for (const slot of ['slot-relief', 'slot-basemap']) assert.deepEqual(layer(s, slot), { id: slot, type: 'background', layout: { visibility: 'none' } });
    // A name along the middle of its line, away from the stations where names and places crowd;
    // the pictograms, when shown, all along it, upright.
    for (const id of ['run-labels', 'lift-labels']) assert.equal(layer(s, id).layout['symbol-placement'], 'line-center', id);
    assert.equal(layer(s, 'runs-difficulty').layout['symbol-placement'], 'line');
    assert.equal(layer(s, 'runs-difficulty').layout['icon-rotation-alignment'], 'viewport');
    assert.equal(value(layer(s, 'run-labels'), 'text-field', { name: 'La Combe', ref: '7' }).toString(), 'La Combe');
    assert.equal(value(layer(s, 'run-labels'), 'text-field', { name: null, ref: '7' }).toString(), '7');
    assert.equal(value(layer(s, 'lift-labels'), 'text-field', { name: 'Télésiège du Bois', ref: 'B' }).toString(), 'Télésiège du Bois');
    for (const id of LABELLED) assert.deepEqual(layer(s, id).layout['text-font'], [`${palette.fontText} SemiBold`], id);
  }
});

test('a place shows its pastille and its pictogram, with its name below, which gives way first', () => {
  for (const { name, palette, style: s } of STYLES) {
    const l = layer(s, 'poi-labels');
    const restaurant = { kind: 'restaurant', name: 'Le Comptoir des Louves' };
    assert.equal(value(l, 'text-field', restaurant).toString(), 'Le Comptoir des Louves', name);
    assert.equal(value(l, 'icon-image', restaurant), 'place_restaurant', name);
    assert.equal(value(l, 'icon-image', { kind: 'first_aid' }), 'place_first_aid', name);
    assert.equal(value(l, 'icon-color', restaurant), palette.poiFg, name);
    assert.equal(l.layout['text-anchor'], 'top', name);
    const [x, y] = l.layout['text-offset'];
    assert.equal(x, 0, name);
    assert.ok(y >= 1, name);
    assert.equal(l.layout['text-optional'], true, name);
  }
});

test('every colour of a style is a colour of its palette in design/dist', () => {
  for (const { name, palette, style: s } of STYLES) {
    const found = colours(s);
    assert.ok(found.length >= 10, name);
    for (const colour of found) assert.ok(Object.values(palette).includes(colour), `${name}: ${colour} is no token of the palette`);
  }
});

test('every colour of a style comes from the token of its role, even where tokens share a value', () => {
  // A palette where each token has a colour of its own: a colour written by hand, or the token of
  // another role, shows.
  const real = PALETTES['givre-dark'];
  const keys = Object.keys(real).filter((key) => real[key].startsWith('#'));
  const synthetic = { ...real, ...Object.fromEntries(keys.map((key, index) => [key, `#${(index + 1).toString(16).padStart(6, '0')}`])) };
  const token = Object.fromEntries(keys.map((key) => [synthetic[key], key]));
  assert.equal(Object.keys(token).length, keys.length);
  for (const scheme of ['light', 'dark']) {
    const s = style('givre', scheme, synthetic);
    for (const colour of colours(s)) assert.ok(Object.hasOwn(token, colour), `${scheme}: ${colour} is no token`);
    const role = (id, key, properties) => token[value(layer(s, id), key, properties)];
    assert.equal(role('background', 'background-color'), 'mapBase', scheme);
    assert.equal(role('lifts', 'line-color'), 'lift', scheme);
    assert.equal(role('stations', 'circle-color'), 'lift', scheme);
    assert.equal(role('stations', 'circle-stroke-color'), 'halo', scheme);
    assert.equal(role('pois', 'circle-color'), 'poiBg', scheme);
    assert.equal(role('pois', 'circle-stroke-color'), 'poiFg', scheme);
    assert.equal(role('poi-labels', 'icon-color'), 'poiFg', scheme);
    assert.equal(role('runs-unrated', 'line-color'), 'text2', scheme);
    assert.equal(role('run-casings', 'line-color', downhill({})), 'runCasing', scheme);
    for (const id of LABELLED) {
      assert.equal(role(id, 'text-color'), 'label', `${scheme} ${id}`);
      assert.equal(role(id, 'text-halo-color'), 'halo', `${scheme} ${id}`);
    }
  }
});

test('a run takes the colour, the casing and the pictogram of its difficulty in the convention of its resort', () => {
  for (const { name, palette, style: s } of STYLES) {
    for (const convention of CONVENTIONS) {
      for (const [difficulty, [colour, casing, pictogram]] of Object.entries(RATED[convention])) {
        const run = downhill({ convention, difficulty, name: 'La Combe' });
        const at = `${name}, ${convention}, ${difficulty}`;
        assert.equal(line(s, run).id, DASHED.includes(pictogram) ? 'runs-dashed' : 'runs', at);
        assert.ok(passes(layer(s, 'runs-difficulty'), run), at);
        assert.equal(value(line(s, run), 'line-color', run), palette[colour], at);
        assert.equal(value(layer(s, 'run-casings'), 'line-color', run), palette[casing], at);
        assert.equal(value(layer(s, 'runs-difficulty'), 'icon-image', run), pictogram, at);
      }
    }
  }
});

test('a known hard difficulty never looks like an unknown one', () => {
  // What a style draws for a run: each layer that draws it, with its colours and its image.
  const look = (s, run) =>
    s.layers
      .filter((l) => l.source === 'runs' && passes(l, run))
      .map((l) => [l.id, ...colourKeys(l).map((key) => value(l, key, run)), l.layout?.['icon-image'] === undefined ? null : value(l, 'icon-image', run)]);
  for (const { name, palette, style: s } of STYLES) {
    for (const convention of CONVENTIONS) {
      const unknown = look(s, downhill({ convention, difficulty: null }));
      for (const difficulty of ['expert', 'freeride', 'extreme']) {
        const run = downhill({ convention, difficulty });
        const at = `${name}, ${convention}, ${difficulty}`;
        assert.notDeepEqual(look(s, run), unknown, at);
        assert.notEqual(line(s, run).id, 'runs-unrated', at);
        assert.equal(value(line(s, run), 'line-color', run), palette[HARD[difficulty][0]], at);
        assert.ok(passes(layer(s, 'runs-difficulty'), run), at);
      }
    }
  }
});

// The legend says what the drawing of each level in design/dist/pictograms carries, as the user
// chose it on the sheets (decisions 0018 and 0019): the colour of its level, alone, and an outline
// in the casing of its run, of the width the legend gives, or none. In the dark, a black level
// keeps 2 px of the grey casing of the black run; the freeride, yellow, has its outline and its
// track in ink, its casing, in both schemes.
const DRAWINGS = '../../design/dist/pictograms/';
// The shapes of an SVG, each by its attributes, the colours in lower case.
const shapes = (svg) =>
  [...svg.matchAll(/<(?:polygon|path|rect|circle)\b([^>]*)>/g)].map(([, attributes]) => Object.fromEntries([...attributes.matchAll(/([a-z-]+)="([^"]*)"/g)].map(([, key, found]) => [key, found.toLowerCase()])));

test('the legend says of each pictogram what its drawing in design/dist carries: its colour and its outline', () => {
  const outlines = new Set();
  for (const { name, palette } of STYLES) {
    const scheme = name.split('-')[1];
    for (const convention of CONVENTIONS) {
      for (const entry of legend(scheme, palette, convention).filter((found) => found.pictogram !== null)) {
        const at = `${name}, ${convention}, ${entry.pictogram}`;
        const drawn = shapes(read(`${DRAWINGS}${entry.pictogram}_${scheme}.svg`));
        assert.ok(drawn.length > 0, at);
        assert.deepEqual([...new Set(drawn.map((shape) => shape.fill).filter((fill) => fill !== 'none'))], [entry.colour], at);
        const stroked = drawn.filter((shape) => (shape.stroke ?? 'none') !== 'none');
        assert.deepEqual([...new Set(stroked.map((shape) => shape.stroke))], entry.outline > 0 ? [entry.casing] : [], at);
        for (const shape of stroked) assert.equal(Math.round(Number(shape['stroke-width'])), entry.outline, at);
        outlines.add(`${scheme} ${entry.pictogram} ${entry.outline}`);
      }
    }
  }
  // The levels with an outline: the black ones in the dark, the freeride in both schemes.
  assert.deepEqual(
    [...outlines].filter((found) => !found.endsWith(' 0')).sort(),
    ['dark run_black 2', 'dark run_double_black 2', 'dark run_extreme 2', 'dark run_freeride 2', 'light run_freeride 2'],
  );
});

// The images that the style names, and that the apps add (decision 0016): those of the levels in
// each scheme, those of the places and of the lifts in one colour, one for each kind of the bundle.
test('every image the style names has its drawing in design/dist/pictograms, and every drawing there is one', () => {
  const levels = new Set();
  for (const { style: s } of STYLES) {
    for (const convention of CONVENTIONS) {
      for (const run of DIFFICULTIES.map((difficulty) => downhill({ convention, difficulty })).filter((found) => passes(layer(s, 'runs-difficulty'), found))) {
        levels.add(value(layer(s, 'runs-difficulty'), 'icon-image', run));
      }
    }
  }
  assert.equal(levels.size, 7);
  const places = SCHEMA.poi.properties.kind.enum.map((kind) => value(layer(STYLES[0].style, 'poi-labels'), 'icon-image', { kind }));
  const lifts = SCHEMA.lift.properties.kind.enum.map((kind) => `lift_${kind}`);
  const named = [...[...levels].flatMap((level) => [`${level}_light.svg`, `${level}_dark.svg`]), ...[...places, ...lifts].map((image) => `${image}.svg`)];
  assert.deepEqual(readdirSync(new URL(DRAWINGS, import.meta.url)).sort(), named.sort());
});

// The choice of the user, on 16 December 2026: on the map, the colour of a run gives its
// difficulty, and its pictogram goes to the legend. An option of the apps, off by default, shows
// the pictograms on the map, for those who do not tell the colours apart: it shows the layer
// runs-difficulty (decision 0016). With the option off, no pictogram is drawn that the map does
// not need: those of the places, the one cue of what a place is, and, with the sprite of J1, those
// of the types of lifts, so that a skier sees at once what a lift is.
test('with the option off, the map draws no pictogram but those of the places and of the types of lifts', () => {
  // The keys of `l` that draw an image: its icon, its patterns.
  const imageKeys = (l) => [...Object.keys(l.layout ?? {}), ...Object.keys(l.paint ?? {})].filter((key) => key === 'icon-image' || key.endsWith('-pattern'));
  // For each source, the features to try, and the images a visible layer may draw for them.
  const runs = [...CONVENTIONS, 'mars'].flatMap((convention) => [...DIFFICULTIES, 'Easy'].map((difficulty) => downhill({ convention, difficulty })));
  const kinds = (of) => SCHEMA[of].properties.kind.enum;
  const ALLOWED = {
    runs: [runs, []],
    lifts: [kinds('lift').map((kind) => ({ kind, name: 'Télésiège du Bois' })), kinds('lift').map((kind) => `lift_${kind}`)],
    stations: [[{ id: 'n-1', name: null }], []],
    pois: [kinds('poi').map((kind) => ({ kind, name: 'Le Comptoir des Louves' })), kinds('poi').map((kind) => `place_${kind}`)],
  };
  for (const { name, style: s } of STYLES) {
    const visible = s.layers.filter((l) => l.layout?.visibility !== 'none' && imageKeys(l).length > 0);
    assert.ok(visible.some((l) => l.id === 'poi-labels'), name);
    for (const l of visible) {
      const [features, images] = ALLOWED[l.source] ?? assert.fail(`${name}: ${l.id} draws images from ${l.source}`);
      for (const key of imageKeys(l)) {
        for (const properties of features) {
          const image = value(l, key, properties);
          assert.ok(images.includes(image), `${name}: ${l.id} draws ${image} for ${JSON.stringify(properties)}`);
        }
      }
    }
  }
});

test('the pictograms of the difficulties wait in the layer runs-difficulty, hidden until an app shows it', () => {
  for (const { name, style: s } of STYLES) {
    const l = layer(s, 'runs-difficulty');
    assert.equal(l.layout.visibility, 'none', name);
    // Shown, it draws the pictogram of every rated run, and of no other, as design/dist draws it:
    // the style neither colours nor outlines it.
    for (const run of ALL_RATED) assert.ok(passes(l, run) && String(value(l, 'icon-image', run)).startsWith('run_'), `${name}: ${JSON.stringify(run)}`);
    assert.equal(l.paint, undefined, name);
    for (const run of UNRATED) assert.ok(!passes(l, run), `${name}: ${JSON.stringify(run)}`);
    // Only the slots and this layer start hidden.
    assert.deepEqual(s.layers.filter((found) => found.layout?.visibility === 'none').map((found) => found.id), ['slot-relief', 'slot-basemap', 'runs-difficulty'], name);
  }
});

test('the legend gives each difficulty of a convention as the map draws it, from the easiest, then the unknown one', () => {
  for (const { name, palette, style: s } of STYLES) {
    const scheme = name.split('-')[1];
    for (const convention of CONVENTIONS) {
      const entries = legend(scheme, palette, convention);
      const at = `${name}, ${convention}`;
      // Every rated difficulty once, in the order of the bundle, easiest first.
      assert.deepEqual(entries.flatMap((entry) => entry.difficulties), DIFFICULTIES.filter((difficulty) => Object.hasOwn(RATED[convention], difficulty)), at);
      for (const entry of entries.slice(0, -1)) {
        for (const difficulty of entry.difficulties) {
          const run = downhill({ convention, difficulty });
          const pictograms = layer(s, 'runs-difficulty');
          assert.deepEqual(
            [entry.pictogram, entry.colour, entry.casing, entry.dashed],
            [value(pictograms, 'icon-image', run), value(line(s, run), 'line-color', run), value(layer(s, 'run-casings'), 'line-color', run), line(s, run).id === 'runs-dashed'],
            `${at}, ${difficulty}`,
          );
        }
      }
      // A rating once: North America and Japan give novice and easy one green.
      assert.equal(new Set(entries.map((entry) => entry.rating)).size, entries.length, at);
      const unknown = downhill({ convention, difficulty: null });
      assert.deepEqual(entries.at(-1), {
        rating: null,
        difficulties: [],
        pictogram: null,
        colour: value(line(s, unknown), 'line-color', unknown),
        casing: value(layer(s, 'run-casings'), 'line-color', unknown),
        outline: 0,
        dashed: true,
      }, at);
    }
  }
});

test('the legend of a convention the style does not know is the unknown difficulty alone, as the map draws its runs', () => {
  for (const { name, palette } of STYLES) {
    const [unknown] = legend(name.split('-')[1], palette, 'europe').slice(-1);
    for (const convention of ['mars', 'constructor', '__proto__', null, undefined]) assert.deepEqual(legend(name.split('-')[1], palette, convention), [unknown], `${name}, ${convention}`);
  }
});

test('a run of no difficulty known in its convention is neutral, never in the colour of a run', () => {
  for (const { name, palette, style: s } of STYLES) {
    const reserved = RUN_COLOURS.map((key) => palette[key]);
    for (const run of UNRATED) {
      const at = `${name}, ${JSON.stringify(run)}`;
      assert.deepEqual([...RUN_LINES, 'runs-difficulty'].map((id) => passes(layer(s, id), run)), [false, false, true, false], at);
      for (const l of s.layers.filter((found) => found.source === 'runs' && passes(found, run))) {
        for (const key of colourKeys(l)) assert.ok(!reserved.includes(value(l, key, run)), `${at}: ${l.id} ${key}`);
      }
      // Past their filters too, the layers of rated runs give it no colour of a run.
      for (const id of ['runs', 'runs-dashed']) assert.equal(value(layer(s, id), 'line-color', run), palette.text2, `${at}: ${id}`);
      assert.equal(value(layer(s, 'runs-difficulty'), 'icon-image', run), null, at);
    }
    assert.equal(layer(s, 'runs-unrated').paint['line-color'], palette.text2, name);
  }
});

test('the pictograms tell every difficulty apart without colour: one for each difficulty of a run, a dashed line without one', () => {
  for (const { name, palette, style: s } of STYLES) {
    const pictograms = new Map();
    for (const convention of [...CONVENTIONS, 'mars']) {
      for (const difficulty of DIFFICULTIES) {
        const run = downhill({ convention, difficulty });
        const colour = value(line(s, run), 'line-color', run);
        const pictogram = passes(layer(s, 'runs-difficulty'), run) ? value(layer(s, 'runs-difficulty'), 'icon-image', run) : null;
        assert.equal(pictogram !== null, RUN_COLOURS.some((key) => palette[key] === colour), `${name}, ${convention}, ${difficulty}`);
        if (pictogram !== null) pictograms.set(pictogram, [...(pictograms.get(pictogram) ?? []), colour]);
      }
    }
    // A pictogram has one colour, and no two colours share one: green, blue, red, black, the double
    // black and extreme, black too, and the yellow freeride.
    assert.equal(pictograms.size, 7, name);
    for (const [pictogram, seen] of pictograms) assert.equal(new Set(seen).size, 1, `${name}: ${pictogram}`);
    assert.equal(new Set([...pictograms.values()].map(([colour]) => colour)).size, 5, name);
    assert.equal(layer(s, 'runs').paint['line-dasharray'], undefined, name);
    for (const id of ['runs-dashed', 'runs-unrated']) assert.ok(layer(s, id).paint['line-dasharray'].length >= 2, `${name}: ${id}`);
  }
});

test('the names of the map pass AAA on its background and on their halo, in the four palettes', () => {
  for (const { name, style: s } of STYLES) {
    const background = layer(s, 'background').paint['background-color'];
    const labelled = s.layers.filter((l) => l.layout?.['text-field'] !== undefined);
    assert.deepEqual(labelled.map((l) => l.id), LABELLED, name);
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
    for (const run of [...CONVENTIONS.flatMap((convention) => DIFFICULTIES.map((difficulty) => downhill({ convention, difficulty }))), ...UNRATED]) {
      const [colour, casing] = [value(line(s, run), 'line-color', run), value(layer(s, 'run-casings'), 'line-color', run)];
      assert.ok(graphic(colour, background) || (graphic(casing, background) && graphic(colour, casing)), `${name}: ${JSON.stringify(run)}`);
    }
    assert.ok(graphic(value(layer(s, 'lifts'), 'line-color'), background), `${name}: lifts`);
    assert.ok(graphic(value(layer(s, 'stations'), 'circle-color'), background), `${name}: stations`);
    assert.ok(graphic(value(layer(s, 'pois'), 'circle-stroke-color'), background), `${name}: places`);
  }
});

test('every pictogram of a difficulty, or its outline of 2 px, stands out from the background, in the four palettes', () => {
  // 3 for a graphic, as above. A pictogram that does not reach it on its own does on an outline of
  // 2 px at least: 1 px does not carry its shape.
  for (const { name, palette, style: s } of STYLES) {
    const background = layer(s, 'background').paint['background-color'];
    for (const convention of CONVENTIONS) {
      for (const entry of legend(name.split('-')[1], palette, convention).filter((found) => found.pictogram !== null)) {
        const stands = (colour) => contrastRatio(colour, background) >= 3;
        assert.ok(stands(entry.colour) || (entry.outline >= 2 && stands(entry.casing)), `${name}: ${convention}, ${entry.pictogram}`);
      }
    }
  }
});

test('every difficulty takes the level that contracts/README.md gives it in each convention', () => {
  const [, header, rows] = read('../../contracts/README.md').match(/^(\| `difficulty` \|.*)\n\|[-|]+\|\n((?:\|.*\n)+)/m) ?? assert.fail('no table of the levels');
  const cells = (row) => row.split('|').slice(1, -1).map((cell) => cell.trim());
  assert.deepEqual(cells(header).slice(1), CONVENTIONS.map((convention) => `\`${convention}\``));
  // The levels of the table, by the pictogram of each.
  const LEVELS = { vert: 'run_green', bleu: 'run_blue', rouge: 'run_red', noir: 'run_black', 'double noir': 'run_double_black', freeride: 'run_freeride', extrême: 'run_extreme', aucun: null };
  const table = rows.trim().split('\n').map(cells);
  assert.deepEqual(table.map(([difficulty]) => difficulty), DIFFICULTIES.map((difficulty) => `\`${difficulty}\``));
  for (const { name, style: s } of STYLES) {
    const l = layer(s, 'runs-difficulty');
    for (const [index, [, ...levels]] of table.entries()) {
      for (const [column, level] of levels.entries()) {
        const run = downhill({ convention: CONVENTIONS[column], difficulty: DIFFICULTIES[index] });
        assert.ok(Object.hasOwn(LEVELS, level), level);
        assert.equal(passes(l, run) ? value(l, 'icon-image', run) : null, LEVELS[level], `${name}: ${JSON.stringify(run)}`);
      }
    }
  }
});

test('a lift is a thin line, at most half as wide as a run, and nothing but a run takes the colour of a run', () => {
  for (const { name, palette, style: s } of STYLES) {
    for (const zoom of ZOOMS) {
      const lift = value(layer(s, 'lifts'), 'line-width', {}, zoom);
      for (const id of RUN_LINES) assert.ok(lift <= value(layer(s, id), 'line-width', downhill({}), zoom) / 2, `${name}: ${id} at ${zoom}`);
    }
    const reserved = RUN_COLOURS.map((key) => palette[key]);
    for (const l of s.layers.filter((found) => found.source !== 'runs')) {
      for (const colour of colours(l)) assert.ok(!reserved.includes(colour), `${name}: ${l.id} in ${colour}`);
    }
  }
});

test('only the runs of the alpine area are drawn: nordic, touring, sledging, walking, play and snow parks wait for J4', () => {
  for (const { name, style: s } of STYLES) {
    for (const kind of [...KINDS, 'Downhill', null, undefined]) {
      for (const difficulty of ['easy', 'freeride', null]) {
        const run = { kind, convention: 'europe', difficulty, name: 'La Combe' };
        const drawn = drawing(s, run);
        assert.equal(drawn.length > 0, ALPINE.includes(kind), `${name}, ${kind}, ${difficulty}`);
        if (drawn.length > 0) assert.equal(line(s, run).id === 'runs-unrated', difficulty === null, `${name}, ${kind}, ${difficulty}`);
      }
    }
    // The reference resort: its nordic Piste des Lacs, easy, is no blue run; the 12 others show.
    const runs = features(BUNDLE).runs.features.map((feature) => feature.properties);
    const lacs = runs.find((run) => run.id === 'r-piste-des-lacs') ?? assert.fail('no Piste des Lacs');
    assert.deepEqual([lacs.kind, lacs.difficulty], ['nordic', 'easy']);
    assert.deepEqual(drawing(s, lacs), [], name);
    assert.equal(runs.filter((run) => drawing(s, run).length > 0).length, 12, name);
  }
});

test('every source of the resort credits OpenStreetMap and OpenSkiMap, with a link to their copyright, as docs/donnees.md asks', () => {
  // The credit and the link of docs/donnees.md, which the credit line of the bundles repeats. The
  // test reads the bundle, not the doc: style.yml runs on a change of the bundle, not of docs/.
  const credit = BUNDLE.attribution;
  const copyright = 'https://www.openstreetmap.org/copyright';
  assert.equal(credit, '© OpenStreetMap contributors, OpenSkiMap');
  for (const { name, style: s } of STYLES) {
    const attributions = Object.entries(s.sources).map(([source, { attribution }]) => [source, attribution]);
    assert.deepEqual(attributions.map(([source]) => source), ['runs', 'lifts', 'stations', 'pois'], name);
    for (const [source, attribution] of attributions) {
      assert.equal(typeof attribution, 'string', `${name} ${source}`);
      // The text that MapLibre shows, and its one link, to the copyright of OpenStreetMap.
      assert.equal(attribution.replace(/<[^>]*>/g, ''), credit, `${name} ${source}`);
      assert.deepEqual([...attribution.matchAll(/<a [^>]*>/g)].map(([tag]) => tag), [`<a href="${copyright}">`], `${name} ${source}`);
    }
    // The same line on every source, which MapLibre shows once.
    assert.equal(new Set(attributions.map(([, attribution]) => attribution)).size, 1, name);
  }
});

test('every line grows wider from zoom 12 to zoom 17, and holds its width past them', () => {
  for (const { name, style: s } of STYLES) {
    const at = (id, zoom) => value(layer(s, id), 'line-width', downhill({}), zoom);
    for (const id of LINES) {
      assert.ok(at(id, 12) > 0 && at(id, 12) < at(id, 14) && at(id, 14) < at(id, 17), `${name}: ${id}`);
      assert.equal(at(id, 0), at(id, 12), `${name}: ${id}`);
      assert.equal(at(id, 24), at(id, 17), `${name}: ${id}`);
    }
    // Close in, a run reads as a band and a lift as a line, not as hairlines.
    for (const id of RUN_LINES) assert.ok(at(id, 17) >= 3, `${name}: ${id}`);
    assert.ok(at('lifts', 17) >= 1.5, `${name}: lifts`);
  }
});

test('a run sits on a wider casing, a dash has its gap, a symbol its halo, a station its size, a name its size', () => {
  for (const { name, style: s } of STYLES) {
    for (const zoom of ZOOMS) {
      const casing = value(layer(s, 'run-casings'), 'line-width', downhill({}), zoom);
      for (const id of RUN_LINES) assert.ok(casing > value(layer(s, id), 'line-width', downhill({}), zoom), `${name}: ${id} at ${zoom}`);
    }
    for (const id of ['runs-dashed', 'runs-unrated']) {
      const [dash, gap] = layer(s, id).paint['line-dasharray'];
      assert.ok(dash > 0 && gap > 0, `${name}: ${id}`);
    }
    // The identity asks for large texts; its type scale comes with wave 1: 13 px until then.
    for (const id of LABELLED) {
      assert.ok(value(layer(s, id), 'text-halo-width') >= 1, `${name}: ${id}`);
      assert.ok(value(layer(s, id), 'text-size') >= 13, `${name}: ${id}`);
    }
    for (const id of ['stations', 'pois']) {
      assert.ok(value(layer(s, id), 'circle-radius') >= 3, `${name}: ${id}`);
      assert.ok(value(layer(s, id), 'circle-stroke-width') >= 1, `${name}: ${id}`);
    }
  }
});
