// The MapLibre style of the map (style spec v8), for one palette: a theme, Givre or Poudreuse, in a
// scheme, light or dark, and the legend of its difficulties. Every colour is a token of
// design/dist/schuss-theme.css (decision 0016).

// The rule of each palette in schuss-theme.css (decision 0010): Givre on :root, Poudreuse by
// data-theme, the dark scheme forced by data-scheme. The rules under prefers-color-scheme, indented,
// repeat the dark ones.
const RULES = {
  ':root': 'givre-light',
  ':root[data-theme="poudreuse"]': 'poudreuse-light',
  ':root[data-scheme="dark"]': 'givre-dark',
  ':root[data-theme="poudreuse"][data-scheme="dark"]': 'poudreuse-dark',
};

// The palettes of schuss-theme.css by name, each token in camelCase. As in the cascade, what :root
// sets (the fonts) reaches every palette that does not set it again. A font is a stack, its family
// first in quotes: the style asks for that family.
export function palettes(css) {
  const rules = {};
  for (const [, selector, body] of css.matchAll(/^(:root\S*) \{\n([^}]*)\}/gm)) {
    const name = RULES[selector] ?? fail(`schuss-theme.css: no palette has the rule ${selector}`);
    for (const [, key, value] of body.matchAll(/--schuss-([a-z0-9-]+): ([^;]+);/g)) {
      const first = value.startsWith('"') ? value.slice(1, value.indexOf('"', 1)) : value;
      rules[name] = { ...rules[name], [key.replace(/-([a-z0-9])/g, (_, letter) => letter.toUpperCase())]: first };
    }
  }
  return Object.fromEntries(Object.values(RULES).map((name) => [name, { ...rules['givre-light'], ...rules[name] }]));
}

function fail(message) {
  throw new Error(message);
}

// The rating of each difficulty of OpenStreetMap (piste:difficulty) in each convention of the
// bundle (decision 0005). A known hard difficulty never looks like an unknown one, which has no
// rating: expert is a double black everywhere, extreme black and dashed, freeride yellow and
// dashed (decisions 0016 and 0019).
const HARD = { expert: 'doubleBlack', freeride: 'freeride', extreme: 'extreme' };
const CONVENTIONS = {
  europe: { novice: 'green', easy: 'blue', intermediate: 'red', advanced: 'black', ...HARD },
  north_america: { novice: 'green', easy: 'green', intermediate: 'blue', advanced: 'black', ...HARD },
  japan: { novice: 'green', easy: 'green', intermediate: 'red', advanced: 'black', ...HARD },
};
// The width of the outline that the drawing of a level carries, in the casing of its run, by
// scheme, as on the sheets the user chose (decisions 0018 and 0019): in the dark, a black level
// reads on 2 px of the casing of the black run, which stands out from the background; the yellow
// of the freeride never stands alone in the light, and has its outline in ink in both schemes.
const DARK_OUTLINE = { dark: 2 };
const INK_OUTLINE = { light: 2, dark: 2 };
// The colour, casing, pictogram and outline of each rating (the levels of contracts/README.md).
// The pictogram is the drawing of the level in design/dist/pictograms, named without its scheme: a
// style is one palette, and the app gives it the drawing of its scheme (decision 0018). The
// freeride is cased in ink on the map, as its drawing is (design/README.md).
const RATINGS = {
  green: { colour: 'runGreen', casing: 'runCasing', pictogram: 'run_green' },
  blue: { colour: 'runBlue', casing: 'runCasing', pictogram: 'run_blue' },
  red: { colour: 'runRed', casing: 'runCasing', pictogram: 'run_red' },
  black: { colour: 'runBlack', casing: 'runCasingBlack', pictogram: 'run_black', outline: DARK_OUTLINE },
  doubleBlack: { colour: 'runBlack', casing: 'runCasingBlack', pictogram: 'run_double_black', outline: DARK_OUTLINE },
  freeride: { colour: 'runFreeride', casing: 'runBlack', pictogram: 'run_freeride', outline: INK_OUTLINE, dashed: true },
  extreme: { colour: 'runBlack', casing: 'runCasingBlack', pictogram: 'run_extreme', outline: DARK_OUTLINE, dashed: true },
};

// The token of `name` in `palette`.
const tokenOf = (palette, name, where) => palette[name] ?? fail(`${where}: no token ${name} in design/dist`);

// The legend of the difficulties of a convention, easiest first: for each rating, the difficulties
// it gives, and its pictogram, colours, outline and dash as the map draws them; then the runs of no
// difficulty known in the convention, all of them for a convention the style does not know.
export function legend(scheme, palette, convention) {
  const token = (name) => tokenOf(palette, name, `${scheme} legend`);
  const ratings = Object.hasOwn(CONVENTIONS, convention) ? CONVENTIONS[convention] : {};
  const entries = [];
  for (const [difficulty, rating] of Object.entries(ratings)) {
    const found = entries.find((entry) => entry.rating === rating);
    if (found !== undefined) {
      found.difficulties.push(difficulty);
      continue;
    }
    const { pictogram, colour, casing, outline, dashed } = RATINGS[rating];
    entries.push({ rating, difficulties: [difficulty], pictogram, colour: token(colour), casing: token(casing), outline: outline?.[scheme] ?? 0, dashed: dashed === true });
  }
  return [...entries, { rating: null, difficulties: [], pictogram: null, colour: token('text2'), casing: token('runCasing'), outline: 0, dashed: true }];
}

// An expression that gives `pick(rating)` for a run rated in the convention of its resort, and
// `otherwise` for any other.
const rated = (pick, otherwise) => [
  'match',
  ['get', 'convention'],
  ...Object.entries(CONVENTIONS).flatMap(([convention, ratings]) => [
    convention,
    ['match', ['get', 'difficulty'], ...Object.entries(ratings).flatMap(([difficulty, rating]) => [difficulty, pick(RATINGS[rating])]), otherwise],
  ]),
  otherwise,
];

// The features of the resort, which the apps give with setData: empty until then. Each comes
// from OpenStreetMap through OpenSkiMap, and carries their credit, which MapLibre shows on the map
// with its link (docs/donnees.md).
const SOURCES = ['runs', 'lifts', 'stations', 'pois'];
const ATTRIBUTION = '<a href="https://www.openstreetmap.org/copyright">© OpenStreetMap contributors</a>, OpenSkiMap';
const empty = () => ({ type: 'geojson', data: { type: 'FeatureCollection', features: [] }, attribution: ATTRIBUTION });
// A slot: a hidden layer that marks where the layers of the relief or the basemap will go
// (map.addLayer(layer, slot)).
const slot = (id) => ({ id, type: 'background', layout: { visibility: 'none' } });
// A width in pixels that grows with the zoom: half of `base` at zoom 12, one and a half at 17.
const width = (base) => ['interpolate', ['linear'], ['zoom'], 12, base / 2, 17, base * 1.5];
// The widths of a run, of its casing and of a lift: a lift is a thin line, half a run at most.
const RUN = 2.5;
const CASING = RUN + 2;
const LIFT = RUN / 2;
const DASHES = [2, 1.5];
// The runs of the alpine area: its runs and its connections. The other activities
// (cross-country, sledging, ski touring) and the snow parks come with J4 (docs/cadrage.md): a snow
// park in the colour of its difficulty would read as a run.
const alpine = ['match', ['get', 'kind'], ['downhill', 'connection'], true, false];

export function style(theme, scheme, palette) {
  const token = (name) => tokenOf(palette, name, `${theme} ${scheme}`);
  const neutral = token('text2');
  const label = (field, layout, paint) => ({
    layout: { 'text-field': field, 'text-font': [`${token('fontText')} SemiBold`], 'text-size': 13, ...layout },
    paint: { 'text-color': token('label'), 'text-halo-color': token('halo'), 'text-halo-width': 1.5, ...paint },
  });
  // A name along the middle of its line, away from the stations where names and places crowd.
  const along = { 'symbol-placement': 'line-center' };
  const isRated = rated(() => true, false);
  const drawn = (filter) => ['all', alpine, filter];
  const colour = rated((r) => token(r.colour), neutral);
  const name = ['coalesce', ['get', 'name'], ['get', 'ref']];
  return {
    version: 8,
    name: `Schuss ${theme} ${scheme}`,
    metadata: { 'schuss:theme': theme, 'schuss:scheme': scheme },
    glyphs: 'glyphs/{fontstack}/{range}.pbf',
    sources: Object.fromEntries(SOURCES.map((source) => [source, empty()])),
    layers: [
      { id: 'background', type: 'background', paint: { 'background-color': token('mapBase') } },
      slot('slot-relief'),
      slot('slot-basemap'),
      { id: 'run-casings', type: 'line', source: 'runs', filter: alpine, paint: { 'line-color': rated((r) => token(r.casing), token('runCasing')), 'line-width': width(CASING) } },
      { id: 'runs', type: 'line', source: 'runs', filter: drawn(rated((r) => !r.dashed, false)), paint: { 'line-color': colour, 'line-width': width(RUN) } },
      { id: 'runs-dashed', type: 'line', source: 'runs', filter: drawn(rated((r) => r.dashed === true, false)), paint: { 'line-color': colour, 'line-width': width(RUN), 'line-dasharray': DASHES } },
      { id: 'runs-unrated', type: 'line', source: 'runs', filter: drawn(['!', isRated]), paint: { 'line-color': neutral, 'line-width': width(RUN), 'line-dasharray': DASHES } },
      { id: 'lifts', type: 'line', source: 'lifts', paint: { 'line-color': token('lift'), 'line-width': width(LIFT) } },
      { id: 'stations', type: 'circle', source: 'stations', paint: { 'circle-color': token('lift'), 'circle-radius': 3.5, 'circle-stroke-color': token('halo'), 'circle-stroke-width': 1.5 } },
      { id: 'pois', type: 'circle', source: 'pois', paint: { 'circle-color': token('poiBg'), 'circle-radius': 11, 'circle-stroke-color': token('poiFg'), 'circle-stroke-width': 1 } },
      // The pictograms of the difficulties, hidden: on the map, the colour of a run gives its
      // difficulty, and the pictogram goes to the legend. An option of the apps, off by default,
      // shows this layer for those who do not tell the colours apart (decisions 0016 and 0018).
      // The drawings carry their colours and outlines: the style neither colours nor outlines them.
      {
        id: 'runs-difficulty',
        type: 'symbol',
        source: 'runs',
        filter: drawn(isRated),
        layout: { visibility: 'none', 'symbol-placement': 'line', 'symbol-spacing': 180, 'icon-image': rated((r) => r.pictogram, ''), 'icon-rotation-alignment': 'viewport' },
      },
      { id: 'run-labels', type: 'symbol', source: 'runs', filter: alpine, ...label(name, along) },
      { id: 'lift-labels', type: 'symbol', source: 'lifts', ...label(name, along) },
      {
        id: 'poi-labels',
        type: 'symbol',
        source: 'pois',
        ...label(
          ['get', 'name'],
          { 'icon-image': ['concat', 'place_', ['get', 'kind']], 'text-anchor': 'top', 'text-offset': [0, 1.2], 'text-optional': true },
          { 'icon-color': token('poiFg') },
        ),
      },
    ],
  };
}
