// The MapLibre style of the map (style spec v8), for one palette: a theme, Givre or Poudreuse, in a
// scheme, light or dark. Every colour is a token of design/dist/schuss-theme.css (decision 0016).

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
// sets (the fonts) reaches every palette that does not set it again.
export function palettes(css) {
  const rules = {};
  for (const [, selector, body] of css.matchAll(/^(:root\S*) \{\n([^}]*)\}/gm)) {
    const name = RULES[selector] ?? fail(`schuss-theme.css: no palette has the rule ${selector}`);
    for (const [, key, value] of body.matchAll(/--schuss-([a-z0-9-]+): "?([^";]+)"?;/g)) {
      rules[name] = { ...rules[name], [key.replace(/-([a-z0-9])/g, (_, letter) => letter.toUpperCase())]: value };
    }
  }
  return Object.fromEntries(Object.values(RULES).map((name) => [name, { ...rules['givre-light'], ...rules[name] }]));
}

function fail(message) {
  throw new Error(message);
}

// The rating of each difficulty of OpenStreetMap (piste:difficulty) in each convention of the
// bundle (decision 0005); a difficulty that a convention does not name has none (decision 0016).
const CONVENTIONS = {
  europe: { novice: 'green', easy: 'blue', intermediate: 'red', advanced: 'black' },
  north_america: { novice: 'green', easy: 'green', intermediate: 'blue', advanced: 'black', expert: 'doubleBlack' },
  japan: { novice: 'green', easy: 'green', intermediate: 'red', advanced: 'black' },
};
// The colour, casing and pictogram of each rating. The pictogram goes with the colour
// (docs/identite.md): a round, a square, a triangle, a diamond, and two for the double black.
const RATINGS = {
  green: { colour: 'runGreen', casing: 'runCasing', pictogram: 'difficulty-circle' },
  blue: { colour: 'runBlue', casing: 'runCasing', pictogram: 'difficulty-square' },
  red: { colour: 'runRed', casing: 'runCasing', pictogram: 'difficulty-triangle' },
  black: { colour: 'runBlack', casing: 'runCasingBlack', pictogram: 'difficulty-diamond' },
  doubleBlack: { colour: 'runBlack', casing: 'runCasingBlack', pictogram: 'difficulty-double-diamond' },
};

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

// The features of the resort, which the apps give with setData: empty until then.
const SOURCES = ['runs', 'lifts', 'stations', 'pois'];
const empty = () => ({ type: 'geojson', data: { type: 'FeatureCollection', features: [] } });
// A slot: a hidden layer that marks where the layers of the relief or the basemap will go
// (map.addLayer(layer, slot)).
const slot = (id) => ({ id, type: 'background', layout: { visibility: 'none' } });
// A width in pixels that grows with the zoom: half of `base` at zoom 12, one and a half at 17.
const width = (base) => ['interpolate', ['linear'], ['zoom'], 12, base / 2, 17, base * 1.5];

export function style(theme, scheme, palette) {
  const token = (name) => palette[name] ?? fail(`${theme} ${scheme}: no token ${name} in design/dist`);
  const neutral = token('text2');
  const label = (field, layout, paint) => ({
    layout: { 'text-field': field, 'text-font': [`${token('fontText')} SemiBold`], 'text-size': 13, ...layout },
    paint: { 'text-color': token('label'), 'text-halo-color': token('halo'), 'text-halo-width': 1.5, ...paint },
  });
  const along = { 'symbol-placement': 'line' };
  const isRated = rated(() => true, false);
  // In the dark, the black pictogram of a black run reads on its outline: 2 px of the casing of the
  // black run, which stands out from the background (the choice of the user, decision 0016).
  const outline = scheme === 'dark' ? rated((r) => (r.colour === 'runBlack' ? 2 : 1), 1) : 1;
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
      { id: 'run-casings', type: 'line', source: 'runs', paint: { 'line-color': rated((r) => token(r.casing), token('runCasing')), 'line-width': width(4.5) } },
      { id: 'runs', type: 'line', source: 'runs', filter: isRated, paint: { 'line-color': rated((r) => token(r.colour), neutral), 'line-width': width(2.5) } },
      { id: 'runs-unrated', type: 'line', source: 'runs', filter: ['!', isRated], paint: { 'line-color': neutral, 'line-width': width(2), 'line-dasharray': [2, 1.5] } },
      { id: 'lifts', type: 'line', source: 'lifts', paint: { 'line-color': token('lift'), 'line-width': width(1.5) } },
      { id: 'stations', type: 'circle', source: 'stations', paint: { 'circle-color': token('lift'), 'circle-radius': 3.5, 'circle-stroke-color': token('halo'), 'circle-stroke-width': 1.5 } },
      { id: 'pois', type: 'circle', source: 'pois', paint: { 'circle-color': token('poiBg'), 'circle-radius': 11, 'circle-stroke-color': token('poiFg'), 'circle-stroke-width': 1 } },
      {
        id: 'run-pictograms',
        type: 'symbol',
        source: 'runs',
        filter: isRated,
        layout: { ...along, 'symbol-spacing': 180, 'icon-image': rated((r) => r.pictogram, ''), 'icon-rotation-alignment': 'viewport' },
        paint: { 'icon-color': rated((r) => token(r.colour), neutral), 'icon-halo-color': rated((r) => token(r.casing), neutral), 'icon-halo-width': outline },
      },
      { id: 'run-labels', type: 'symbol', source: 'runs', ...label(name, along) },
      { id: 'lift-labels', type: 'symbol', source: 'lifts', ...label(name, along) },
      {
        id: 'poi-labels',
        type: 'symbol',
        source: 'pois',
        ...label(
          ['get', 'name'],
          { 'icon-image': ['concat', 'poi-', ['get', 'kind']], 'text-anchor': 'top', 'text-offset': [0, 1.2], 'text-optional': true },
          { 'icon-color': token('poiFg') },
        ),
      },
    ],
  };
}
